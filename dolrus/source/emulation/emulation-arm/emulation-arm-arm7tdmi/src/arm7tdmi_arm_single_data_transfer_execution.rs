use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::{evaluate_arm_shifted_register_operand, prepare_program_counter_for_control_transfer, should_execute_arm_opcode};

use crate::arm7tdmi_arm_single_data_transfer_execution_outcome::Arm7tdmiArmSingleDataTransferExecutionOutcome;
use crate::arm7tdmi_arm_single_data_transfer_opcode::{
    Arm7tdmiArmSingleDataTransferOffset, Arm7tdmiArmSingleDataTransferOpcode, decode_arm7tdmi_arm_single_data_transfer_opcode,
};
use crate::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

const ARM_CONTROL_TRANSFER_TARGET_MASK: u32 = 0xFFFF_FFFE;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ResolvedArm7tdmiArmSingleDataTransfer {
    address: u32,
    base_register_index: usize,
    base_writeback_value: Option<u32>,
}

pub fn try_execute_arm7tdmi_arm_single_data_transfer_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u32,
) -> Result<Option<Arm7tdmiArmSingleDataTransferExecutionOutcome>, DolrusError> {
    let Some(single_data_transfer_opcode) = decode_arm7tdmi_arm_single_data_transfer_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Arm {
        return Err(arm7tdmi_arm_single_data_transfer_execution_mode_error());
    }

    if !should_execute_arm_opcode(opcode, register_file.program_status_register()) {
        return Ok(Some(Arm7tdmiArmSingleDataTransferExecutionOutcome::ConditionFailed));
    }

    let execution_outcome = match single_data_transfer_opcode {
        Arm7tdmiArmSingleDataTransferOpcode::Load {
            base_register_index,
            destination_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset,
        } => execute_arm7tdmi_arm_load(
            register_file,
            memory,
            base_register_index,
            destination_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset,
        )?,
        Arm7tdmiArmSingleDataTransferOpcode::Store {
            base_register_index,
            source_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset,
        } => execute_arm7tdmi_arm_store(
            register_file,
            memory,
            base_register_index,
            source_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset,
        )?,
    };

    Ok(Some(execution_outcome))
}

fn execute_arm7tdmi_arm_load(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    base_register_index: usize,
    destination_register_index: usize,
    access_width: Arm7tdmiMemoryAccessWidth,
    add_offset: bool,
    pre_index: bool,
    writeback: bool,
    offset: Arm7tdmiArmSingleDataTransferOffset,
) -> Result<Arm7tdmiArmSingleDataTransferExecutionOutcome, DolrusError> {
    let resolved_transfer = resolve_arm7tdmi_arm_single_data_transfer(register_file, base_register_index, add_offset, pre_index, writeback, offset)?;

    if let Some(base_writeback_value) = resolved_transfer.base_writeback_value {
        apply_arm7tdmi_arm_base_writeback(register_file, base_register_index, base_writeback_value)?;
    }

    let loaded_value = memory.load(resolved_transfer.address, access_width)?;
    if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        let target_instruction_address = loaded_value & ARM_CONTROL_TRANSFER_TARGET_MASK;
        prepare_program_counter_for_control_transfer(register_file, target_instruction_address, ArmExecutionMode::Arm)?;

        return Ok(match resolved_transfer.base_writeback_value {
            Some(base_writeback_value) => Arm7tdmiArmSingleDataTransferExecutionOutcome::LoadProgramCounterWithWriteback {
                target_instruction_address,
                base_register_index: resolved_transfer.base_register_index,
                base_value: base_writeback_value,
            },
            None => Arm7tdmiArmSingleDataTransferExecutionOutcome::LoadProgramCounter { target_instruction_address },
        });
    }

    register_file.write_register(destination_register_index, loaded_value)?;
    Ok(match resolved_transfer.base_writeback_value {
        Some(base_writeback_value) => Arm7tdmiArmSingleDataTransferExecutionOutcome::LoadRegisterWithWriteback {
            register_index: destination_register_index,
            value: loaded_value,
            base_register_index: resolved_transfer.base_register_index,
            base_value: base_writeback_value,
        },
        None => Arm7tdmiArmSingleDataTransferExecutionOutcome::LoadRegister {
            register_index: destination_register_index,
            value: loaded_value,
        },
    })
}

fn execute_arm7tdmi_arm_store(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    base_register_index: usize,
    source_register_index: usize,
    access_width: Arm7tdmiMemoryAccessWidth,
    add_offset: bool,
    pre_index: bool,
    writeback: bool,
    offset: Arm7tdmiArmSingleDataTransferOffset,
) -> Result<Arm7tdmiArmSingleDataTransferExecutionOutcome, DolrusError> {
    let resolved_transfer = resolve_arm7tdmi_arm_single_data_transfer(register_file, base_register_index, add_offset, pre_index, writeback, offset)?;
    let stored_value = resolve_arm7tdmi_arm_store_value(register_file, source_register_index)?;
    memory.store(resolved_transfer.address, access_width, stored_value)?;

    if let Some(base_writeback_value) = resolved_transfer.base_writeback_value {
        apply_arm7tdmi_arm_base_writeback(register_file, base_register_index, base_writeback_value)?;
        return Ok(Arm7tdmiArmSingleDataTransferExecutionOutcome::StoreWithWriteback {
            base_register_index: resolved_transfer.base_register_index,
            value: base_writeback_value,
        });
    }

    Ok(Arm7tdmiArmSingleDataTransferExecutionOutcome::Store)
}

fn resolve_arm7tdmi_arm_single_data_transfer(
    register_file: &ArmRegisterFile,
    base_register_index: usize,
    add_offset: bool,
    pre_index: bool,
    writeback: bool,
    offset: Arm7tdmiArmSingleDataTransferOffset,
) -> Result<ResolvedArm7tdmiArmSingleDataTransfer, DolrusError> {
    let base_address = register_file.read_register(base_register_index)?;
    let offset_value = match offset {
        Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset) => immediate_offset,
        Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec) => evaluate_arm_shifted_register_operand(register_file, offset_operand_spec)?.value,
    };

    let indexed_address = if add_offset {
        base_address.wrapping_add(offset_value)
    } else {
        base_address.wrapping_sub(offset_value)
    };
    let address = if pre_index { indexed_address } else { base_address };
    let base_writeback_value = if writeback { Some(indexed_address) } else { None };

    Ok(ResolvedArm7tdmiArmSingleDataTransfer {
        address,
        base_register_index,
        base_writeback_value,
    })
}

fn resolve_arm7tdmi_arm_store_value(
    register_file: &ArmRegisterFile,
    source_register_index: usize,
) -> Result<u32, DolrusError> {
    let source_value = register_file.read_register(source_register_index)?;
    if source_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        return Ok(source_value.wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes()));
    }

    Ok(source_value)
}

fn apply_arm7tdmi_arm_base_writeback(
    register_file: &mut ArmRegisterFile,
    base_register_index: usize,
    base_writeback_value: u32,
) -> Result<(), DolrusError> {
    if base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        let target_instruction_address = base_writeback_value & ARM_CONTROL_TRANSFER_TARGET_MASK;
        prepare_program_counter_for_control_transfer(register_file, target_instruction_address, ArmExecutionMode::Arm)?;
        return Ok(());
    }

    register_file.write_register(base_register_index, base_writeback_value)
}

fn arm7tdmi_arm_single_data_transfer_execution_mode_error() -> DolrusError {
    DolrusError::new("arm7tdmi ARM single-data-transfer execution requires ARM state")
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::try_execute_arm7tdmi_arm_single_data_transfer_opcode;
    use crate::{
        Arm7tdmiAlignedMemory, Arm7tdmiArmSingleDataTransferExecutionOutcome, Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth, load_arm7tdmi_default_memory,
        store_arm7tdmi_default_memory,
    };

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
        next_load_value: u32,
        last_access: Option<RecordedMemoryAccess>,
        access_count: usize,
    }

    impl Arm7tdmiMemory for RecordingMemory {
        fn load(
            &mut self,
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
        ) -> Result<u32, DolrusError> {
            self.access_count += 1;
            self.last_access = Some(RecordedMemoryAccess::Load { address, access_width });
            Ok(self.next_load_value)
        }

        fn store(
            &mut self,
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
            value: u32,
        ) -> Result<(), DolrusError> {
            self.access_count += 1;
            self.last_access = Some(RecordedMemoryAccess::Store { address, access_width, value });
            Ok(())
        }
    }

    #[derive(Default)]
    struct DefaultAccessMemory {
        word_value: u32,
        last_word_load_address: Option<u32>,
    }

    impl Arm7tdmiAlignedMemory for DefaultAccessMemory {
        fn load_byte(
            &mut self,
            _address: u32,
        ) -> Result<u8, DolrusError> {
            Ok(self.word_value as u8)
        }

        fn load_halfword_aligned(
            &mut self,
            _aligned_address: u32,
        ) -> Result<u16, DolrusError> {
            Ok(self.word_value as u16)
        }

        fn load_word_aligned(
            &mut self,
            aligned_address: u32,
        ) -> Result<u32, DolrusError> {
            self.last_word_load_address = Some(aligned_address);
            Ok(self.word_value)
        }

        fn store_byte(
            &mut self,
            _address: u32,
            _value: u8,
        ) -> Result<(), DolrusError> {
            Ok(())
        }

        fn store_halfword_aligned(
            &mut self,
            _aligned_address: u32,
            _value: u16,
        ) -> Result<(), DolrusError> {
            Ok(())
        }

        fn store_word_aligned(
            &mut self,
            _aligned_address: u32,
            _value: u32,
        ) -> Result<(), DolrusError> {
            Ok(())
        }
    }

    impl Arm7tdmiMemory for DefaultAccessMemory {
        fn load(
            &mut self,
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
        ) -> Result<u32, DolrusError> {
            load_arm7tdmi_default_memory(self, address, access_width)
        }

        fn store(
            &mut self,
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
            value: u32,
        ) -> Result<(), DolrusError> {
            store_arm7tdmi_default_memory(self, address, access_width, value)
        }
    }

    #[test]
    fn ignores_non_matching_or_translated_opcodes() {
        let mut register_file = ArmRegisterFile::default();
        let mut memory = RecordingMemory::default();

        let non_matching_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE3A0_0001).unwrap();
        let translated_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE4B2_1004).unwrap();

        assert_eq!(non_matching_outcome, None);
        assert_eq!(translated_outcome, None);
        assert_eq!(memory.access_count, 0);
    }

    #[test]
    fn reports_condition_failures_without_mutating_registers_or_memory() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x0200_0000).unwrap();
        register_file.write_register(1, 0x1111_1111).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x2222_2222,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0x0592_1000).unwrap();

        assert_eq!(execution_outcome, Some(Arm7tdmiArmSingleDataTransferExecutionOutcome::ConditionFailed));
        assert_eq!(register_file.read_register(2).unwrap(), 0x0200_0000);
        assert_eq!(register_file.read_register(1).unwrap(), 0x1111_1111);
        assert_eq!(memory.access_count, 0);
    }

    #[test]
    fn executes_preindexed_word_load_with_writeback() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x1234_5678,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE5B2_1034).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmSingleDataTransferExecutionOutcome::LoadRegisterWithWriteback {
                register_index: 1,
                value: 0x1234_5678,
                base_register_index: 2,
                base_value: 0x0200_0034,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x1234_5678);
        assert_eq!(register_file.read_register(2).unwrap(), 0x0200_0034);
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Load {
                address: 0x0200_0034,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
            })
        );
    }

    #[test]
    fn executes_register_offset_loads_with_interpreter_shift_rules() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(5, 0x0200_0000).unwrap();
        register_file.write_register(7, 3).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0xCAFE_BABE,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE795_6107).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmSingleDataTransferExecutionOutcome::LoadRegister {
                register_index: 6,
                value: 0xCAFE_BABE,
            })
        );
        assert_eq!(register_file.read_register(6).unwrap(), 0xCAFE_BABE);
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Load {
                address: 0x0200_000C,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
            })
        );
    }

    #[test]
    fn executes_postindexed_byte_stores_and_writes_back_after_the_store() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(3, 0x0300_0000).unwrap();
        register_file.write_register(4, 0x0000_00AB).unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE443_4020).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmSingleDataTransferExecutionOutcome::StoreWithWriteback {
                base_register_index: 3,
                value: 0x02FF_FFE0,
            })
        );
        assert_eq!(register_file.read_register(3).unwrap(), 0x02FF_FFE0);
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Store {
                address: 0x0300_0000,
                access_width: Arm7tdmiMemoryAccessWidth::Byte,
                value: 0x0000_00AB,
            })
        );
    }

    #[test]
    fn stores_the_program_counter_plus_four_like_mgba() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(0, 0x0200_0000).unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE580_F000).unwrap();

        assert_eq!(execution_outcome, Some(Arm7tdmiArmSingleDataTransferExecutionOutcome::Store));
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Store {
                address: 0x0200_0000,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
                value: 0x0800_000C,
            })
        );
    }

    #[test]
    fn rotates_unaligned_word_loads_using_default_arm7tdmi_memory_rules() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(0, 0x0800_0001).unwrap();
        let mut memory = DefaultAccessMemory {
            word_value: 0x1122_3344,
            ..DefaultAccessMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE590_1000).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmSingleDataTransferExecutionOutcome::LoadRegister {
                register_index: 1,
                value: 0x4411_2233,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x4411_2233);
        assert_eq!(memory.last_word_load_address, Some(0x0800_0000));
    }

    #[test]
    fn applies_load_writeback_before_overwriting_the_same_destination_register() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(1, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0xCAFE_BABE,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE491_1004).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmSingleDataTransferExecutionOutcome::LoadRegisterWithWriteback {
                register_index: 1,
                value: 0xCAFE_BABE,
                base_register_index: 1,
                base_value: 0x0200_0004,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0xCAFE_BABE);
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Load {
                address: 0x0200_0000,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
            })
        );
    }

    #[test]
    fn loads_the_program_counter_through_control_transfer_writeback() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(0, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x0800_0101,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE590_F000).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmSingleDataTransferExecutionOutcome::LoadProgramCounter {
                target_instruction_address: 0x0800_0100,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0108
        );
    }

    #[test]
    fn rejects_execution_from_thumb_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();
        let mut memory = RecordingMemory::default();

        let error = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE590_1000).unwrap_err();

        assert_eq!(error.message(), "arm7tdmi ARM single-data-transfer execution requires ARM state");
    }
}
