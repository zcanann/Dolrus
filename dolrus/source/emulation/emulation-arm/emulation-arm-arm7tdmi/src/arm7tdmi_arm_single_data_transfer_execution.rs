use common_errors::DolrusError;
use emulation_arm_core::{ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::{evaluate_arm_shifted_register_operand, should_execute_arm_opcode};

use crate::arm7tdmi_arm_load_store_support::{
    ResolvedArm7tdmiArmLoadStore, apply_arm7tdmi_arm_load_result, finish_arm7tdmi_arm_store, resolve_arm7tdmi_arm_load_store, resolve_arm7tdmi_arm_store_value,
};
use crate::arm7tdmi_arm_single_data_transfer_opcode::{
    Arm7tdmiArmSingleDataTransferOffset, Arm7tdmiArmSingleDataTransferOpcode, decode_arm7tdmi_arm_single_data_transfer_opcode,
};
use crate::{Arm7tdmiArmLoadStoreExecutionOutcome, Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

pub fn try_execute_arm7tdmi_arm_single_data_transfer_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u32,
) -> Result<Option<Arm7tdmiArmLoadStoreExecutionOutcome>, DolrusError> {
    let Some(single_data_transfer_opcode) = decode_arm7tdmi_arm_single_data_transfer_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Arm {
        return Err(arm7tdmi_arm_single_data_transfer_execution_mode_error());
    }

    if !should_execute_arm_opcode(opcode, register_file.program_status_register()) {
        return Ok(Some(Arm7tdmiArmLoadStoreExecutionOutcome::ConditionFailed));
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
) -> Result<Arm7tdmiArmLoadStoreExecutionOutcome, DolrusError> {
    let resolved_transfer = resolve_arm7tdmi_arm_single_data_transfer(register_file, base_register_index, add_offset, pre_index, writeback, offset)?;
    let loaded_value = match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => memory.load_data_byte_value(resolved_transfer.address)?,
        Arm7tdmiMemoryAccessWidth::Halfword => memory.load_data_halfword_value(resolved_transfer.address)?,
        Arm7tdmiMemoryAccessWidth::Word => memory.load_data_word_value(resolved_transfer.address)?,
    };
    apply_arm7tdmi_arm_load_result(register_file, destination_register_index, loaded_value, resolved_transfer)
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
) -> Result<Arm7tdmiArmLoadStoreExecutionOutcome, DolrusError> {
    let resolved_transfer = resolve_arm7tdmi_arm_single_data_transfer(register_file, base_register_index, add_offset, pre_index, writeback, offset)?;
    let stored_value = resolve_arm7tdmi_arm_store_value(register_file, source_register_index)?;
    match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => memory.store_data_byte_value(resolved_transfer.address, stored_value)?,
        Arm7tdmiMemoryAccessWidth::Halfword => memory.store_data_halfword_value(resolved_transfer.address, stored_value)?,
        Arm7tdmiMemoryAccessWidth::Word => memory.store_data_word_value(resolved_transfer.address, stored_value)?,
    }
    finish_arm7tdmi_arm_store(register_file, resolved_transfer)
}

fn resolve_arm7tdmi_arm_single_data_transfer(
    register_file: &ArmRegisterFile,
    base_register_index: usize,
    add_offset: bool,
    pre_index: bool,
    writeback: bool,
    offset: Arm7tdmiArmSingleDataTransferOffset,
) -> Result<ResolvedArm7tdmiArmLoadStore, DolrusError> {
    let offset_value = match offset {
        Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset) => immediate_offset,
        Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec) => evaluate_arm_shifted_register_operand(register_file, offset_operand_spec)?.value,
    };

    resolve_arm7tdmi_arm_load_store(register_file, base_register_index, add_offset, pre_index, writeback, offset_value)
}

fn arm7tdmi_arm_single_data_transfer_execution_mode_error() -> DolrusError {
    DolrusError::new("arm7tdmi ARM single-data-transfer execution requires ARM state")
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::try_execute_arm7tdmi_arm_single_data_transfer_opcode;
    use crate::arm7tdmi_default_memory_access::{Arm7tdmiAlignedMemory, load_arm7tdmi_default_memory, store_arm7tdmi_default_memory};
    use crate::{Arm7tdmiArmLoadStoreExecutionOutcome, Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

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
    fn ignores_non_matching_opcodes_and_invalid_register_shift_offsets() {
        let mut register_file = ArmRegisterFile::default();
        let mut memory = RecordingMemory::default();

        let non_matching_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE3A0_0001).unwrap();
        let invalid_register_shift_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE792_6117).unwrap();

        assert_eq!(non_matching_outcome, None);
        assert_eq!(invalid_register_shift_outcome, None);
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

        assert_eq!(execution_outcome, Some(Arm7tdmiArmLoadStoreExecutionOutcome::ConditionFailed));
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
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegisterWithWriteback {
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
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegister {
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
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::StoreWithWriteback {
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
    fn executes_translated_word_loads_through_the_existing_postindexed_path() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x1357_9BDF,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE4B2_1004).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegisterWithWriteback {
                register_index: 1,
                value: 0x1357_9BDF,
                base_register_index: 2,
                base_value: 0x0200_0004,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x1357_9BDF);
        assert_eq!(register_file.read_register(2).unwrap(), 0x0200_0004);
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Load {
                address: 0x0200_0000,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
            })
        );
    }

    #[test]
    fn executes_translated_register_offset_byte_stores_through_the_existing_postindexed_path() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x0300_0000).unwrap();
        register_file.write_register(1, 0x0000_00AB).unwrap();
        register_file.write_register(3, 0x0000_0008).unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, 0xE6E2_1003).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::StoreWithWriteback {
                base_register_index: 2,
                value: 0x0300_0008,
            })
        );
        assert_eq!(register_file.read_register(2).unwrap(), 0x0300_0008);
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

        assert_eq!(execution_outcome, Some(Arm7tdmiArmLoadStoreExecutionOutcome::Store));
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
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegister {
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
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegisterWithWriteback {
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
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::LoadProgramCounter {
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
