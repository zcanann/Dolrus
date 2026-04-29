use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::prepare_program_counter_for_control_transfer;

use crate::Arm7tdmiMemory;
use crate::arm7tdmi_block_data_transfer_support::{
    ARM7TDMI_BLOCK_DATA_TRANSFER_TARGET_MASK, execute_arm7tdmi_block_data_transfer_load_words_with_plan,
    execute_arm7tdmi_block_data_transfer_store_words_with_plan, execute_arm7tdmi_block_data_transfer_store_words_without_pc_adjustment_with_plan,
    resolve_arm7tdmi_block_data_transfer_start_address_from_transferred_bytes, resolve_arm7tdmi_block_data_transfer_writeback_value_from_transferred_bytes,
};
use crate::arm7tdmi_thumb_block_data_transfer_execution_outcome::{
    Arm7tdmiThumbBlockDataTransferBaseWriteback, Arm7tdmiThumbBlockDataTransferExecutionOutcome, Arm7tdmiThumbBlockDataTransferProgramCounterLoad,
};
use crate::arm7tdmi_thumb_block_data_transfer_opcode::{
    Arm7tdmiDecodedThumbBlockDataTransferOpcode, Arm7tdmiThumbBlockDataTransferOpcode, Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
    decode_arm7tdmi_thumb_block_data_transfer_opcode,
};

pub fn try_execute_arm7tdmi_thumb_block_data_transfer_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u16,
) -> Result<Option<Arm7tdmiThumbBlockDataTransferExecutionOutcome>, DolrusError> {
    let Some(block_data_transfer_opcode) = decode_arm7tdmi_thumb_block_data_transfer_opcode(opcode) else {
        return Ok(None);
    };

    execute_decoded_arm7tdmi_thumb_block_data_transfer_opcode(
        register_file,
        memory,
        Arm7tdmiDecodedThumbBlockDataTransferOpcode::new(block_data_transfer_opcode),
    )
    .map(Some)
}

pub fn execute_decoded_arm7tdmi_thumb_block_data_transfer_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    decoded_block_data_transfer_opcode: Arm7tdmiDecodedThumbBlockDataTransferOpcode,
) -> Result<Arm7tdmiThumbBlockDataTransferExecutionOutcome, DolrusError> {
    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Thumb {
        return Err(arm7tdmi_thumb_block_data_transfer_execution_mode_error());
    }

    let transferred_bytes = decoded_block_data_transfer_opcode.transferred_bytes();
    let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();
    let execution_outcome = match decoded_block_data_transfer_opcode.opcode() {
        Arm7tdmiThumbBlockDataTransferOpcode::Load {
            base_register_index,
            register_list,
            increment_address,
            pre_index,
        } => execute_arm7tdmi_thumb_block_data_transfer_load(
            register_file,
            memory,
            base_register_index,
            register_list,
            register_walk_plan,
            transferred_bytes,
            increment_address,
            pre_index,
            decoded_block_data_transfer_opcode.load_skips_base_writeback(),
            decoded_block_data_transfer_opcode.loads_program_counter(),
        )?,
        Arm7tdmiThumbBlockDataTransferOpcode::Store {
            base_register_index,
            register_list,
            increment_address,
            pre_index,
        } => execute_arm7tdmi_thumb_block_data_transfer_store(
            register_file,
            memory,
            base_register_index,
            register_list,
            register_walk_plan,
            transferred_bytes,
            increment_address,
            pre_index,
        )?,
    };

    Ok(execution_outcome)
}

fn execute_arm7tdmi_thumb_block_data_transfer_load(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    base_register_index: usize,
    register_list: u16,
    register_walk_plan: Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
    transferred_bytes: u32,
    increment_address: bool,
    pre_index: bool,
    load_skips_base_writeback: bool,
    loads_program_counter: bool,
) -> Result<Arm7tdmiThumbBlockDataTransferExecutionOutcome, DolrusError> {
    let base_address = register_file.read_register(base_register_index)?;
    let base_writeback = if load_skips_base_writeback {
        None
    } else {
        Some(resolve_arm7tdmi_thumb_block_data_transfer_base_writeback(
            base_register_index,
            base_address,
            transferred_bytes,
            increment_address,
        ))
    };
    let start_address =
        resolve_arm7tdmi_block_data_transfer_start_address_from_transferred_bytes(base_address, transferred_bytes, increment_address, pre_index);

    execute_arm7tdmi_block_data_transfer_load_words_with_plan(register_file, memory, register_walk_plan, start_address)?;

    if let Some(base_writeback) = base_writeback {
        register_file.write_register(base_writeback.register_index, base_writeback.value)?;
    }

    let loaded_program_counter = if loads_program_counter {
        let target_instruction_address = register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)? & ARM7TDMI_BLOCK_DATA_TRANSFER_TARGET_MASK;
        prepare_program_counter_for_control_transfer(register_file, target_instruction_address, ArmExecutionMode::Thumb)?;

        Some(Arm7tdmiThumbBlockDataTransferProgramCounterLoad {
            target_instruction_address,
            target_execution_mode: ArmExecutionMode::Thumb,
        })
    } else {
        None
    };

    Ok(Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple {
        register_list,
        base_writeback,
        loaded_program_counter,
    })
}

fn execute_arm7tdmi_thumb_block_data_transfer_store(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    base_register_index: usize,
    register_list: u16,
    register_walk_plan: Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
    transferred_bytes: u32,
    increment_address: bool,
    pre_index: bool,
) -> Result<Arm7tdmiThumbBlockDataTransferExecutionOutcome, DolrusError> {
    let base_address = register_file.read_register(base_register_index)?;
    let base_writeback = resolve_arm7tdmi_thumb_block_data_transfer_base_writeback(base_register_index, base_address, transferred_bytes, increment_address);
    let start_address =
        resolve_arm7tdmi_block_data_transfer_start_address_from_transferred_bytes(base_address, transferred_bytes, increment_address, pre_index);

    if register_list == 0 {
        execute_arm7tdmi_block_data_transfer_store_words_with_plan(
            register_file,
            memory,
            register_walk_plan,
            start_address,
            resolve_arm7tdmi_thumb_block_data_transfer_store_value,
        )?;
    } else {
        execute_arm7tdmi_block_data_transfer_store_words_without_pc_adjustment_with_plan(register_file, memory, register_walk_plan, start_address)?;
    }
    register_file.write_register(base_writeback.register_index, base_writeback.value)?;

    Ok(Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple { register_list, base_writeback })
}

fn resolve_arm7tdmi_thumb_block_data_transfer_base_writeback(
    base_register_index: usize,
    base_address: u32,
    transferred_bytes: u32,
    increment_address: bool,
) -> Arm7tdmiThumbBlockDataTransferBaseWriteback {
    Arm7tdmiThumbBlockDataTransferBaseWriteback {
        register_index: base_register_index,
        value: resolve_arm7tdmi_block_data_transfer_writeback_value_from_transferred_bytes(base_address, transferred_bytes, increment_address),
    }
}

fn resolve_arm7tdmi_thumb_block_data_transfer_store_value(
    register_file: &ArmRegisterFile,
    register_index: usize,
) -> Result<u32, DolrusError> {
    let register_value = register_file.read_register(register_index)?;
    if register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        return Ok(register_value.wrapping_add(ArmExecutionMode::Thumb.instruction_width_bytes()));
    }

    Ok(register_value)
}
fn arm7tdmi_thumb_block_data_transfer_execution_mode_error() -> DolrusError {
    DolrusError::new("arm7tdmi Thumb block-data-transfer execution requires Thumb state")
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_arm_core::{
        ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile,
    };

    use super::try_execute_arm7tdmi_thumb_block_data_transfer_opcode;
    use crate::arm7tdmi_thumb_block_data_transfer_execution_outcome::{
        Arm7tdmiThumbBlockDataTransferBaseWriteback, Arm7tdmiThumbBlockDataTransferExecutionOutcome, Arm7tdmiThumbBlockDataTransferProgramCounterLoad,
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
                .ok_or_else(|| DolrusError::new("missing Thumb block data-transfer load value"))?;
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
    fn ignores_non_matching_thumb_block_data_transfer_opcodes() {
        let mut register_file = thumb_register_file();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0x4902).unwrap();

        assert_eq!(execution_outcome, None);
        assert!(memory.accesses.is_empty());
    }

    #[test]
    fn executes_store_multiple_in_register_order_and_writes_back_the_misaligned_base() {
        let mut register_file = thumb_register_file();
        register_file.write_register(3, 0x0200_0001).unwrap();
        register_file.write_register(1, 0xAAAA_5555).unwrap();
        register_file.write_register(2, 0xBBBB_6666).unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xC306).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple {
                register_list: 0x0006,
                base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                    register_index: 3,
                    value: 0x0200_0009,
                },
            })
        );
        assert_eq!(register_file.read_register(3).unwrap(), 0x0200_0009);
        assert_eq!(
            memory.accesses,
            vec![
                RecordedMemoryAccess::Store {
                    address: 0x0200_0000,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0xAAAA_5555,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0200_0004,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0xBBBB_6666,
                },
            ]
        );
    }

    #[test]
    fn skips_load_writeback_when_the_base_register_is_in_the_register_list() {
        let mut register_file = thumb_register_file();
        register_file.write_register(0, 0x0200_0001).unwrap();
        let mut memory = RecordingMemory {
            next_load_values: vec![0x1111_1111, 0x2222_2222],
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xC803).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0x0003,
                base_writeback: None,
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
    fn loads_the_program_counter_for_empty_load_multiple_register_lists() {
        let mut register_file = thumb_register_file();
        register_file.write_register(0, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory {
            next_load_values: vec![0x0800_0101],
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xC800).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0,
                base_writeback: Some(Arm7tdmiThumbBlockDataTransferBaseWriteback {
                    register_index: 0,
                    value: 0x0200_0040,
                }),
                loaded_program_counter: Some(Arm7tdmiThumbBlockDataTransferProgramCounterLoad {
                    target_instruction_address: 0x0800_0100,
                    target_execution_mode: ArmExecutionMode::Thumb,
                }),
            })
        );
        assert_eq!(register_file.read_register(0).unwrap(), 0x0200_0040);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0104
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
    fn stores_the_thumb_program_counter_plus_two_for_empty_store_multiple_register_lists() {
        let mut register_file = thumb_register_file();
        register_file.write_register(0, 0x0200_0001).unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0006)
            .unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xC000).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple {
                register_list: 0,
                base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                    register_index: 0,
                    value: 0x0200_0041,
                },
            })
        );
        assert_eq!(register_file.read_register(0).unwrap(), 0x0200_0041);
        assert_eq!(
            memory.accesses,
            vec![RecordedMemoryAccess::Store {
                address: 0x0200_0000,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
                value: 0x0800_0008,
            }]
        );
    }

    #[test]
    fn executes_push_with_link_register_writeback_without_touching_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_negative(true);
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7F10)
            .unwrap();
        register_file.write_register(4, 0xAAAA_0004).unwrap();
        register_file.write_register(5, 0xBBBB_0005).unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0xCCCC_000E)
            .unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xB530).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple {
                register_list: 0x4030,
                base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                    value: 0x0300_7F04,
                },
            })
        );
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7F04
        );
        assert_eq!(
            memory.accesses,
            vec![
                RecordedMemoryAccess::Store {
                    address: 0x0300_7F04,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0xAAAA_0004,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0300_7F08,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0xBBBB_0005,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0300_7F0C,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0xCCCC_000E,
                },
            ]
        );
    }

    #[test]
    fn executes_pop_with_program_counter_load_and_preserves_condition_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_zero(true);
        program_status_register.set_carry(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0200_0001)
            .unwrap();
        let mut memory = RecordingMemory {
            next_load_values: vec![0xCAFE_BABE, 0x0800_0103],
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xBD01).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0x8001,
                base_writeback: Some(Arm7tdmiThumbBlockDataTransferBaseWriteback {
                    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                    value: 0x0200_0009,
                }),
                loaded_program_counter: Some(Arm7tdmiThumbBlockDataTransferProgramCounterLoad {
                    target_instruction_address: 0x0800_0102,
                    target_execution_mode: ArmExecutionMode::Thumb,
                }),
            })
        );
        assert!(!register_file.program_status_register().negative());
        assert!(register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
        assert_eq!(register_file.read_register(0).unwrap(), 0xCAFE_BABE);
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0200_0009
        );
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0106
        );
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
    fn owner_rom_style_thumb_caller_stack_chain_preserves_the_misaligned_stack_pointer_into_the_next_push() {
        let mut register_file = thumb_register_file();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7E2A)
            .unwrap();
        register_file.write_register(6, 0x6666_6666).unwrap();
        register_file.write_register(7, 0x7777_7777).unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0x0802_7729)
            .unwrap();

        let mut memory = RecordingMemory {
            next_load_values: vec![
                0x6666_6666,
                0x7777_7777,
                0x4444_4444,
                0x5555_5555,
                0x6666_6666,
                0x7777_7777,
                0x0801_6FD1,
                0x0803_2899,
            ],
            ..RecordingMemory::default()
        };

        let outer_push_execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xB4C0).unwrap();
        assert_eq!(
            outer_push_execution_outcome,
            Some(Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple {
                register_list: 0x00C0,
                base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                    value: 0x0300_7E22,
                },
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7E22
        );

        let unwind_saved_pair_execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xBC18).unwrap();
        assert_eq!(
            unwind_saved_pair_execution_outcome,
            Some(Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0x0018,
                base_writeback: Some(Arm7tdmiThumbBlockDataTransferBaseWriteback {
                    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                    value: 0x0300_7E2A,
                }),
                loaded_program_counter: None,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7E2A
        );
        assert_eq!(register_file.read_register(3).unwrap(), 0x6666_6666);
        assert_eq!(register_file.read_register(4).unwrap(), 0x7777_7777);

        let unwind_inner_frame_execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xBCF0).unwrap();
        assert_eq!(
            unwind_inner_frame_execution_outcome,
            Some(Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0x00F0,
                base_writeback: Some(Arm7tdmiThumbBlockDataTransferBaseWriteback {
                    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                    value: 0x0300_7E3A,
                }),
                loaded_program_counter: None,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7E3A
        );
        assert_eq!(register_file.read_register(4).unwrap(), 0x4444_4444);
        assert_eq!(register_file.read_register(5).unwrap(), 0x5555_5555);
        assert_eq!(register_file.read_register(6).unwrap(), 0x6666_6666);
        assert_eq!(register_file.read_register(7).unwrap(), 0x7777_7777);

        let unwind_mid_return_execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xBC01).unwrap();
        assert_eq!(
            unwind_mid_return_execution_outcome,
            Some(Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0x0001,
                base_writeback: Some(Arm7tdmiThumbBlockDataTransferBaseWriteback {
                    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                    value: 0x0300_7E3E,
                }),
                loaded_program_counter: None,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7E3E
        );
        assert_eq!(register_file.read_register(0).unwrap(), 0x0801_6FD1);

        let unwind_outer_return_execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xBC01).unwrap();
        assert_eq!(
            unwind_outer_return_execution_outcome,
            Some(Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0x0001,
                base_writeback: Some(Arm7tdmiThumbBlockDataTransferBaseWriteback {
                    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                    value: 0x0300_7E42,
                }),
                loaded_program_counter: None,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7E42
        );
        assert_eq!(register_file.read_register(0).unwrap(), 0x0803_2899);

        let next_caller_push_execution_outcome = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xB530).unwrap();
        assert_eq!(
            next_caller_push_execution_outcome,
            Some(Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple {
                register_list: 0x4030,
                base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                    value: 0x0300_7E36,
                },
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7E36
        );
        assert_eq!(
            memory.accesses,
            vec![
                RecordedMemoryAccess::Store {
                    address: 0x0300_7E20,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x6666_6666,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0300_7E24,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x7777_7777,
                },
                RecordedMemoryAccess::Load {
                    address: 0x0300_7E20,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                },
                RecordedMemoryAccess::Load {
                    address: 0x0300_7E24,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                },
                RecordedMemoryAccess::Load {
                    address: 0x0300_7E28,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                },
                RecordedMemoryAccess::Load {
                    address: 0x0300_7E2C,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                },
                RecordedMemoryAccess::Load {
                    address: 0x0300_7E30,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                },
                RecordedMemoryAccess::Load {
                    address: 0x0300_7E34,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                },
                RecordedMemoryAccess::Load {
                    address: 0x0300_7E38,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                },
                RecordedMemoryAccess::Load {
                    address: 0x0300_7E3C,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0300_7E34,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x4444_4444,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0300_7E38,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x5555_5555,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0300_7E3C,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x0802_7729,
                },
            ]
        );
    }

    #[test]
    fn rejects_execution_from_arm_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut memory = RecordingMemory::default();

        let error = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(&mut register_file, &mut memory, 0xC803).unwrap_err();

        assert_eq!(error.message(), "arm7tdmi Thumb block-data-transfer execution requires Thumb state");
    }

    fn thumb_register_file() -> ArmRegisterFile {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
    }
}
