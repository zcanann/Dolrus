use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmRegisterFile};
use emulation_arm_interpreter::{prepare_program_counter_for_control_transfer, should_execute_arm_opcode};

use crate::Arm7tdmiMemory;
use crate::arm7tdmi_arm_block_data_transfer_execution_outcome::{
    Arm7tdmiArmBlockDataTransferBaseWriteback, Arm7tdmiArmBlockDataTransferExecutionOutcome, Arm7tdmiArmBlockDataTransferProgramCounterLoad,
};
use crate::arm7tdmi_arm_block_data_transfer_opcode::{
    Arm7tdmiArmBlockDataTransferOpcode, Arm7tdmiDecodedArmBlockDataTransferOpcode, decode_arm7tdmi_arm_block_data_transfer_opcode,
};
use crate::arm7tdmi_arm_load_store_support::resolve_arm7tdmi_arm_store_value;
use crate::arm7tdmi_block_data_transfer_support::{
    ARM7TDMI_BLOCK_DATA_TRANSFER_PROGRAM_COUNTER_BIT, ARM7TDMI_BLOCK_DATA_TRANSFER_TARGET_MASK, execute_arm7tdmi_block_data_transfer_load_words_with_arm_plan,
    execute_arm7tdmi_block_data_transfer_store_words_with_arm_plan, resolve_arm7tdmi_block_data_transfer_start_address_from_transferred_bytes,
    resolve_arm7tdmi_block_data_transfer_writeback_value_from_transferred_bytes,
};

pub fn try_execute_arm7tdmi_arm_block_data_transfer_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u32,
) -> Result<Option<Arm7tdmiArmBlockDataTransferExecutionOutcome>, DolrusError> {
    let Some(block_data_transfer_opcode) = decode_arm7tdmi_arm_block_data_transfer_opcode(opcode) else {
        return Ok(None);
    };

    execute_decoded_arm7tdmi_arm_block_data_transfer_opcode(
        register_file,
        memory,
        opcode,
        Arm7tdmiDecodedArmBlockDataTransferOpcode::new(block_data_transfer_opcode),
    )
    .map(Some)
}

pub fn execute_decoded_arm7tdmi_arm_block_data_transfer_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode_bits: u32,
    decoded_block_data_transfer_opcode: Arm7tdmiDecodedArmBlockDataTransferOpcode,
) -> Result<Arm7tdmiArmBlockDataTransferExecutionOutcome, DolrusError> {
    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Arm {
        return Err(arm7tdmi_arm_block_data_transfer_execution_mode_error());
    }

    if !should_execute_arm_opcode(opcode_bits, register_file.program_status_register()) {
        return Ok(Arm7tdmiArmBlockDataTransferExecutionOutcome::ConditionFailed);
    }

    match decoded_block_data_transfer_opcode.opcode() {
        Arm7tdmiArmBlockDataTransferOpcode::Load {
            base_register_index,
            register_list,
            increment_address,
            pre_index,
            special_register_bank,
            writeback,
        } => execute_arm7tdmi_arm_block_data_transfer_load(
            register_file,
            memory,
            decoded_block_data_transfer_opcode,
            base_register_index,
            register_list,
            increment_address,
            pre_index,
            special_register_bank,
            writeback,
        ),
        Arm7tdmiArmBlockDataTransferOpcode::Store {
            base_register_index,
            register_list,
            increment_address,
            pre_index,
            special_register_bank,
            writeback,
        } => execute_arm7tdmi_arm_block_data_transfer_store(
            register_file,
            memory,
            decoded_block_data_transfer_opcode,
            base_register_index,
            register_list,
            increment_address,
            pre_index,
            special_register_bank,
            writeback,
        ),
    }
}

fn execute_arm7tdmi_arm_block_data_transfer_load(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    decoded_block_data_transfer_opcode: Arm7tdmiDecodedArmBlockDataTransferOpcode,
    base_register_index: usize,
    register_list: u16,
    increment_address: bool,
    pre_index: bool,
    special_register_bank: bool,
    writeback: bool,
) -> Result<Arm7tdmiArmBlockDataTransferExecutionOutcome, DolrusError> {
    let current_privilege_mode = register_file.program_status_register().try_privilege_mode()?;
    let base_address = register_file.read_register(base_register_index)?;
    let used_user_register_bank = special_register_bank && register_list != 0 && register_list & ARM7TDMI_BLOCK_DATA_TRANSFER_PROGRAM_COUNTER_BIT == 0;
    let should_restore_program_status_register =
        special_register_bank && !used_user_register_bank && current_privilege_mode.has_saved_program_status_register();
    let previous_privilege_mode = switch_to_user_register_bank_if_needed(register_file, current_privilege_mode, used_user_register_bank)?;
    let transferred_bytes = decoded_block_data_transfer_opcode.transferred_bytes();
    let base_writeback = resolve_arm7tdmi_arm_block_data_transfer_base_writeback(
        base_register_index,
        base_address,
        register_list,
        transferred_bytes,
        increment_address,
        writeback,
        true,
    );
    let start_address =
        resolve_arm7tdmi_block_data_transfer_start_address_from_transferred_bytes(base_address, transferred_bytes, increment_address, pre_index);

    execute_arm7tdmi_block_data_transfer_load_words_with_arm_plan(
        register_file,
        memory,
        decoded_block_data_transfer_opcode.register_walk_plan(),
        start_address,
    )?;

    restore_privilege_mode_if_needed(register_file, previous_privilege_mode)?;

    if let Some(base_writeback) = base_writeback {
        register_file.write_register(base_writeback.register_index, base_writeback.value)?;
    }

    let restored_program_status_register = if should_restore_program_status_register {
        let saved_program_status_register = register_file.saved_program_status_register()?;
        register_file.apply_cpsr(saved_program_status_register)?;
        Some(saved_program_status_register)
    } else {
        None
    };

    let loaded_program_counter = if decoded_block_data_transfer_opcode.loads_program_counter() {
        let target_execution_mode = register_file.program_status_register().execution_mode();
        let target_instruction_address = register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)? & ARM7TDMI_BLOCK_DATA_TRANSFER_TARGET_MASK;
        prepare_program_counter_for_control_transfer(register_file, target_instruction_address, target_execution_mode)?;

        Some(Arm7tdmiArmBlockDataTransferProgramCounterLoad {
            target_instruction_address,
            target_execution_mode,
        })
    } else {
        None
    };

    Ok(Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple {
        register_list,
        base_writeback,
        used_user_register_bank,
        restored_program_status_register,
        loaded_program_counter,
    })
}

fn execute_arm7tdmi_arm_block_data_transfer_store(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    decoded_block_data_transfer_opcode: Arm7tdmiDecodedArmBlockDataTransferOpcode,
    base_register_index: usize,
    register_list: u16,
    increment_address: bool,
    pre_index: bool,
    special_register_bank: bool,
    writeback: bool,
) -> Result<Arm7tdmiArmBlockDataTransferExecutionOutcome, DolrusError> {
    let current_privilege_mode = register_file.program_status_register().try_privilege_mode()?;
    let base_address = register_file.read_register(base_register_index)?;
    let previous_privilege_mode = switch_to_user_register_bank_if_needed(register_file, current_privilege_mode, special_register_bank)?;
    let transferred_bytes = decoded_block_data_transfer_opcode.transferred_bytes();
    let base_writeback = resolve_arm7tdmi_arm_block_data_transfer_base_writeback(
        base_register_index,
        base_address,
        register_list,
        transferred_bytes,
        increment_address,
        writeback,
        false,
    );
    let start_address =
        resolve_arm7tdmi_block_data_transfer_start_address_from_transferred_bytes(base_address, transferred_bytes, increment_address, pre_index);

    execute_arm7tdmi_block_data_transfer_store_words_with_arm_plan(
        register_file,
        memory,
        decoded_block_data_transfer_opcode.register_walk_plan(),
        start_address,
        resolve_arm7tdmi_arm_store_value,
    )?;

    restore_privilege_mode_if_needed(register_file, previous_privilege_mode)?;

    if let Some(base_writeback) = base_writeback {
        register_file.write_register(base_writeback.register_index, base_writeback.value)?;
    }

    Ok(Arm7tdmiArmBlockDataTransferExecutionOutcome::StoreMultiple {
        register_list,
        base_writeback,
        used_user_register_bank: special_register_bank,
    })
}

fn resolve_arm7tdmi_arm_block_data_transfer_base_writeback(
    base_register_index: usize,
    base_address: u32,
    register_list: u16,
    transferred_bytes: u32,
    increment_address: bool,
    writeback: bool,
    load: bool,
) -> Option<Arm7tdmiArmBlockDataTransferBaseWriteback> {
    if !writeback {
        return None;
    }

    if load && register_list & (1 << base_register_index) != 0 {
        return None;
    }

    Some(Arm7tdmiArmBlockDataTransferBaseWriteback {
        register_index: base_register_index,
        value: resolve_arm7tdmi_block_data_transfer_writeback_value_from_transferred_bytes(base_address, transferred_bytes, increment_address),
    })
}

fn switch_to_user_register_bank_if_needed(
    register_file: &mut ArmRegisterFile,
    current_privilege_mode: ArmPrivilegeMode,
    should_switch: bool,
) -> Result<Option<ArmPrivilegeMode>, DolrusError> {
    if !should_switch {
        return Ok(None);
    }

    register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
    Ok(Some(current_privilege_mode))
}

fn restore_privilege_mode_if_needed(
    register_file: &mut ArmRegisterFile,
    previous_privilege_mode: Option<ArmPrivilegeMode>,
) -> Result<(), DolrusError> {
    if let Some(previous_privilege_mode) = previous_privilege_mode {
        register_file.set_privilege_mode(previous_privilege_mode)?;
    }

    Ok(())
}

fn arm7tdmi_arm_block_data_transfer_execution_mode_error() -> DolrusError {
    DolrusError::new("arm7tdmi ARM block-data-transfer execution requires ARM state")
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_arm_core::{
        ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode,
        ArmProgramStatusRegister, ArmRegisterFile,
    };

    use super::try_execute_arm7tdmi_arm_block_data_transfer_opcode;
    use crate::arm7tdmi_arm_block_data_transfer_execution_outcome::{
        Arm7tdmiArmBlockDataTransferBaseWriteback, Arm7tdmiArmBlockDataTransferExecutionOutcome, Arm7tdmiArmBlockDataTransferProgramCounterLoad,
    };
    use crate::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum RecordedMemoryAccess {
        Load {
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
        },
        Store {
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
            value: u32,
        },
    }

    #[derive(Default)]
    struct RecordingMemory {
        next_load_values: Vec<u32>,
        load_index: usize,
        accesses: Vec<RecordedMemoryAccess>,
    }

    impl Arm7tdmiMemory for RecordingMemory {
        fn load(
            &mut self,
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
        ) -> Result<u32, DolrusError> {
            self.accesses
                .push(RecordedMemoryAccess::Load { address, access_width });
            let loaded_value = self
                .next_load_values
                .get(self.load_index)
                .copied()
                .ok_or_else(|| DolrusError::new("missing ARM7TDMI block data-transfer load value"))?;
            self.load_index += 1;
            Ok(loaded_value)
        }

        fn store(
            &mut self,
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
            value: u32,
        ) -> Result<(), DolrusError> {
            self.accesses
                .push(RecordedMemoryAccess::Store { address, access_width, value });
            Ok(())
        }
    }

    #[test]
    fn ignores_non_matching_opcodes() {
        let mut register_file = ArmRegisterFile::default();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE590_1000).unwrap();

        assert_eq!(execution_outcome, None);
        assert!(memory.accesses.is_empty());
    }

    #[test]
    fn reports_condition_failures_without_mutating_registers_or_memory() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(0, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0x08B0_0002).unwrap();

        assert_eq!(execution_outcome, Some(Arm7tdmiArmBlockDataTransferExecutionOutcome::ConditionFailed));
        assert_eq!(register_file.read_register(0).unwrap(), 0x0200_0000);
        assert!(memory.accesses.is_empty());
    }

    #[test]
    fn executes_increment_after_loads_and_skips_writeback_when_the_base_register_is_in_the_list() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(0, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory {
            next_load_values: vec![0x1111_1111, 0x2222_2222],
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE8B0_0003).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0x0003,
                base_writeback: None,
                used_user_register_bank: false,
                restored_program_status_register: None,
                loaded_program_counter: None,
            })
        );
        assert_eq!(register_file.read_register(0).unwrap(), 0x1111_1111);
        assert_eq!(register_file.read_register(1).unwrap(), 0x2222_2222);
        assert_eq!(
            memory.accesses,
            vec![
                RecordedMemoryAccess::Load {
                    address: 0x0200_0000,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                },
                RecordedMemoryAccess::Load {
                    address: 0x0200_0004,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                },
            ]
        );
    }

    #[test]
    fn executes_decrement_before_stores_in_register_order_and_writes_back_after_the_transfer() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(3, 0x0200_0010).unwrap();
        register_file.write_register(1, 0xAAAA_5555).unwrap();
        register_file.write_register(2, 0xBBBB_6666).unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE923_0006).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmBlockDataTransferExecutionOutcome::StoreMultiple {
                register_list: 0x0006,
                base_writeback: Some(Arm7tdmiArmBlockDataTransferBaseWriteback {
                    register_index: 3,
                    value: 0x0200_0008,
                }),
                used_user_register_bank: false,
            })
        );
        assert_eq!(register_file.read_register(3).unwrap(), 0x0200_0008);
        assert_eq!(
            memory.accesses,
            vec![
                RecordedMemoryAccess::Store {
                    address: 0x0200_0008,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0xAAAA_5555,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0200_000C,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0xBBBB_6666,
                },
            ]
        );
    }

    #[test]
    fn aligns_block_transfer_addresses_but_preserves_misaligned_writeback_values() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(0, 0x0800_0001).unwrap();
        register_file.write_register(1, 0x1111_1111).unwrap();
        register_file.write_register(2, 0x2222_2222).unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE8A0_0006).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmBlockDataTransferExecutionOutcome::StoreMultiple {
                register_list: 0x0006,
                base_writeback: Some(Arm7tdmiArmBlockDataTransferBaseWriteback {
                    register_index: 0,
                    value: 0x0800_0009,
                }),
                used_user_register_bank: false,
            })
        );
        assert_eq!(register_file.read_register(0).unwrap(), 0x0800_0009);
        assert_eq!(
            memory.accesses,
            vec![
                RecordedMemoryAccess::Store {
                    address: 0x0800_0000,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x1111_1111,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0800_0004,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x2222_2222,
                },
            ]
        );
    }

    #[test]
    fn owner_rom_style_irq_entry_push_preserves_the_misaligned_system_stack_writeback() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7E42)
            .unwrap();
        register_file.write_register(4, 0x1111_1111).unwrap();
        register_file.write_register(5, 0x2222_2222).unwrap();
        register_file.write_register(6, 0x3333_3333).unwrap();
        register_file.write_register(11, 0x4444_4444).unwrap();
        register_file.write_register(12, 0x5555_5555).unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0x0803_D265)
            .unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0300_29B0)
            .unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE92D_D870).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmBlockDataTransferExecutionOutcome::StoreMultiple {
                register_list: 0xD870,
                base_writeback: Some(Arm7tdmiArmBlockDataTransferBaseWriteback {
                    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                    value: 0x0300_7E26,
                }),
                used_user_register_bank: false,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7E26
        );
        assert_eq!(
            memory.accesses,
            vec![
                RecordedMemoryAccess::Store {
                    address: 0x0300_7E24,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x1111_1111,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0300_7E28,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x2222_2222,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0300_7E2C,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x3333_3333,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0300_7E30,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x4444_4444,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0300_7E34,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x5555_5555,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0300_7E38,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x0803_D265,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0300_7E3C,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x0300_29B4,
                },
            ]
        );
    }

    #[test]
    fn stores_the_program_counter_plus_four_for_empty_store_multiple_register_lists() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(0, 0x0200_0000).unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE8A0_0000).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmBlockDataTransferExecutionOutcome::StoreMultiple {
                register_list: 0,
                base_writeback: Some(Arm7tdmiArmBlockDataTransferBaseWriteback {
                    register_index: 0,
                    value: 0x0200_0040,
                }),
                used_user_register_bank: false,
            })
        );
        assert_eq!(register_file.read_register(0).unwrap(), 0x0200_0040);
        assert_eq!(
            memory.accesses,
            vec![RecordedMemoryAccess::Store {
                address: 0x0200_0000,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
                value: 0x0800_000C,
            }]
        );
    }

    #[test]
    fn loads_the_program_counter_for_empty_load_multiple_register_lists() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(0, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory {
            next_load_values: vec![0x0800_0101],
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE8B0_0000).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0,
                base_writeback: Some(Arm7tdmiArmBlockDataTransferBaseWriteback {
                    register_index: 0,
                    value: 0x0200_0040,
                }),
                used_user_register_bank: false,
                restored_program_status_register: None,
                loaded_program_counter: Some(Arm7tdmiArmBlockDataTransferProgramCounterLoad {
                    target_instruction_address: 0x0800_0100,
                    target_execution_mode: ArmExecutionMode::Arm,
                }),
            })
        );
        assert_eq!(register_file.read_register(0).unwrap(), 0x0200_0040);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0108
        );
        assert_eq!(
            memory.accesses,
            vec![RecordedMemoryAccess::Load {
                address: 0x0200_0000,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
            }]
        );
    }

    #[test]
    fn uses_system_bank_registers_for_store_multiple_with_the_special_register_bank_bit() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();
        register_file.write_register(0, 0x0200_0000).unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0x1111_1111)
            .unwrap();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::System)
            .unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0x2222_2222)
            .unwrap();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE9C0_4000).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmBlockDataTransferExecutionOutcome::StoreMultiple {
                register_list: 0x4000,
                base_writeback: None,
                used_user_register_bank: true,
            })
        );
        assert_eq!(
            memory.accesses,
            vec![RecordedMemoryAccess::Store {
                address: 0x0200_0004,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
                value: 0x2222_2222,
            }]
        );
        assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX).unwrap(), 0x1111_1111);
    }

    #[test]
    fn writes_back_the_current_banked_stack_pointer_after_user_bank_load_multiple() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0200_0000)
            .unwrap();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::System)
            .unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_0000)
            .unwrap();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();
        let mut memory = RecordingMemory {
            next_load_values: vec![0xCAFE_BABE],
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE8FD_0001).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0x0001,
                base_writeback: Some(Arm7tdmiArmBlockDataTransferBaseWriteback {
                    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                    value: 0x0200_0004,
                }),
                used_user_register_bank: true,
                restored_program_status_register: None,
                loaded_program_counter: None,
            })
        );
        assert_eq!(register_file.read_register(0).unwrap(), 0xCAFE_BABE);
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0200_0004
        );

        register_file
            .set_privilege_mode(ArmPrivilegeMode::System)
            .unwrap();
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_0000
        );
    }

    #[test]
    fn writes_back_the_current_banked_stack_pointer_after_user_bank_store_multiple() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0200_0010)
            .unwrap();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::System)
            .unwrap();
        register_file.write_register(0, 0xAAAA_5555).unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_0010)
            .unwrap();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE96D_0001).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmBlockDataTransferExecutionOutcome::StoreMultiple {
                register_list: 0x0001,
                base_writeback: Some(Arm7tdmiArmBlockDataTransferBaseWriteback {
                    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                    value: 0x0200_000C,
                }),
                used_user_register_bank: true,
            })
        );
        assert_eq!(
            memory.accesses,
            vec![RecordedMemoryAccess::Store {
                address: 0x0200_000C,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
                value: 0xAAAA_5555,
            }]
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0200_000C
        );

        register_file
            .set_privilege_mode(ArmPrivilegeMode::System)
            .unwrap();
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_0010
        );
    }

    #[test]
    fn restores_the_saved_program_status_register_for_special_load_multiple_program_counter_transfers() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();
        let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
        saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
        register_file
            .set_saved_program_status_register(saved_program_status_register)
            .unwrap();
        register_file.write_register(0, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory {
            next_load_values: vec![0xAAAA_BBBB, 0x0800_0103],
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE8D0_8001).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0x8001,
                base_writeback: None,
                used_user_register_bank: false,
                restored_program_status_register: Some(saved_program_status_register),
                loaded_program_counter: Some(Arm7tdmiArmBlockDataTransferProgramCounterLoad {
                    target_instruction_address: 0x0800_0102,
                    target_execution_mode: ArmExecutionMode::Thumb,
                }),
            })
        );
        assert_eq!(register_file.read_register(0).unwrap(), 0xAAAA_BBBB);
        assert_eq!(register_file.program_status_register(), saved_program_status_register);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0106
        );
    }

    #[test]
    fn restores_the_saved_program_status_register_for_empty_special_load_multiple_program_counter_transfers() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .set_privilege_mode(ArmPrivilegeMode::Supervisor)
            .unwrap();
        let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
        saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
        register_file
            .set_saved_program_status_register(saved_program_status_register)
            .unwrap();
        register_file.write_register(0, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory {
            next_load_values: vec![0x0800_0103],
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE8D0_0000).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0,
                base_writeback: None,
                used_user_register_bank: false,
                restored_program_status_register: Some(saved_program_status_register),
                loaded_program_counter: Some(Arm7tdmiArmBlockDataTransferProgramCounterLoad {
                    target_instruction_address: 0x0800_0102,
                    target_execution_mode: ArmExecutionMode::Thumb,
                }),
            })
        );
        assert_eq!(register_file.read_register(0).unwrap(), 0x0200_0000);
        assert_eq!(register_file.program_status_register(), saved_program_status_register);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0106
        );
        assert_eq!(
            memory.accesses,
            vec![RecordedMemoryAccess::Load {
                address: 0x0200_0000,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
            }]
        );
    }

    #[test]
    fn rejects_execution_from_thumb_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();
        let mut memory = RecordingMemory::default();

        let error = try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, 0xE8B0_0002).unwrap_err();

        assert_eq!(error.message(), "arm7tdmi ARM block-data-transfer execution requires ARM state");
    }
}
