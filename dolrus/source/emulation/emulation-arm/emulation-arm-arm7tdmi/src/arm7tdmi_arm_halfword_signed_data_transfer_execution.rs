use common_errors::DolrusError;
use emulation_arm_core::{ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::should_execute_arm_opcode;

use crate::arm7tdmi_arm_halfword_signed_data_transfer_opcode::{
    Arm7tdmiArmHalfwordSignedDataTransferOffset, Arm7tdmiArmHalfwordSignedDataTransferOpcode, decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode,
};
use crate::arm7tdmi_arm_load_store_support::{
    ResolvedArm7tdmiArmLoadStore, apply_arm7tdmi_arm_load_result, finish_arm7tdmi_arm_store, resolve_arm7tdmi_arm_load_store, resolve_arm7tdmi_arm_store_value,
};
use crate::{Arm7tdmiArmLoadStoreExecutionOutcome, Arm7tdmiMemory};

pub fn try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u32,
) -> Result<Option<Arm7tdmiArmLoadStoreExecutionOutcome>, DolrusError> {
    let Some(halfword_signed_data_transfer_opcode) = decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Arm {
        return Err(arm7tdmi_arm_halfword_signed_data_transfer_execution_mode_error());
    }

    if !should_execute_arm_opcode(opcode, register_file.program_status_register()) {
        return Ok(Some(Arm7tdmiArmLoadStoreExecutionOutcome::ConditionFailed));
    }

    let execution_outcome = match halfword_signed_data_transfer_opcode {
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        } => execute_arm7tdmi_arm_halfword_load(
            register_file,
            memory,
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        )?,
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        } => execute_arm7tdmi_arm_signed_byte_load(
            register_file,
            memory,
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        )?,
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        } => execute_arm7tdmi_arm_signed_halfword_load(
            register_file,
            memory,
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        )?,
        Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            source_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        } => execute_arm7tdmi_arm_halfword_store(
            register_file,
            memory,
            base_register_index,
            source_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        )?,
    };

    Ok(Some(execution_outcome))
}

fn execute_arm7tdmi_arm_halfword_load(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    base_register_index: usize,
    destination_register_index: usize,
    add_offset: bool,
    pre_index: bool,
    writeback: bool,
    offset: Arm7tdmiArmHalfwordSignedDataTransferOffset,
) -> Result<Arm7tdmiArmLoadStoreExecutionOutcome, DolrusError> {
    let resolved_load_store = resolve_arm7tdmi_arm_halfword_signed_data_transfer(register_file, base_register_index, add_offset, pre_index, writeback, offset)?;
    let loaded_value = memory.load_data_halfword_value(resolved_load_store.address)?;
    apply_arm7tdmi_arm_load_result(register_file, destination_register_index, loaded_value, resolved_load_store)
}

fn execute_arm7tdmi_arm_signed_byte_load(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    base_register_index: usize,
    destination_register_index: usize,
    add_offset: bool,
    pre_index: bool,
    writeback: bool,
    offset: Arm7tdmiArmHalfwordSignedDataTransferOffset,
) -> Result<Arm7tdmiArmLoadStoreExecutionOutcome, DolrusError> {
    let resolved_load_store = resolve_arm7tdmi_arm_halfword_signed_data_transfer(register_file, base_register_index, add_offset, pre_index, writeback, offset)?;
    let loaded_value = sign_extend_byte(memory.load_data_byte_value(resolved_load_store.address)? as u8);
    apply_arm7tdmi_arm_load_result(register_file, destination_register_index, loaded_value, resolved_load_store)
}

fn execute_arm7tdmi_arm_signed_halfword_load(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    base_register_index: usize,
    destination_register_index: usize,
    add_offset: bool,
    pre_index: bool,
    writeback: bool,
    offset: Arm7tdmiArmHalfwordSignedDataTransferOffset,
) -> Result<Arm7tdmiArmLoadStoreExecutionOutcome, DolrusError> {
    let resolved_load_store = resolve_arm7tdmi_arm_halfword_signed_data_transfer(register_file, base_register_index, add_offset, pre_index, writeback, offset)?;
    let loaded_halfword = memory.load_data_halfword_value(resolved_load_store.address)?;
    let loaded_value = if resolved_load_store.address & 1 != 0 {
        sign_extend_byte(loaded_halfword as u8)
    } else {
        sign_extend_halfword(loaded_halfword as u16)
    };
    apply_arm7tdmi_arm_load_result(register_file, destination_register_index, loaded_value, resolved_load_store)
}

fn execute_arm7tdmi_arm_halfword_store(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    base_register_index: usize,
    source_register_index: usize,
    add_offset: bool,
    pre_index: bool,
    writeback: bool,
    offset: Arm7tdmiArmHalfwordSignedDataTransferOffset,
) -> Result<Arm7tdmiArmLoadStoreExecutionOutcome, DolrusError> {
    let resolved_load_store = resolve_arm7tdmi_arm_halfword_signed_data_transfer(register_file, base_register_index, add_offset, pre_index, writeback, offset)?;
    let stored_value = resolve_arm7tdmi_arm_store_value(register_file, source_register_index)?;
    memory.store_data_halfword_value(resolved_load_store.address, stored_value)?;
    finish_arm7tdmi_arm_store(register_file, resolved_load_store)
}

fn resolve_arm7tdmi_arm_halfword_signed_data_transfer(
    register_file: &ArmRegisterFile,
    base_register_index: usize,
    add_offset: bool,
    pre_index: bool,
    writeback: bool,
    offset: Arm7tdmiArmHalfwordSignedDataTransferOffset,
) -> Result<ResolvedArm7tdmiArmLoadStore, DolrusError> {
    let offset_value = match offset {
        Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset) => immediate_offset,
        Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index) => register_file.read_register(offset_register_index)?,
    };

    resolve_arm7tdmi_arm_load_store(register_file, base_register_index, add_offset, pre_index, writeback, offset_value)
}

fn sign_extend_byte(value: u8) -> u32 {
    i32::from(value as i8) as u32
}

fn sign_extend_halfword(value: u16) -> u32 {
    i32::from(value as i16) as u32
}

fn arm7tdmi_arm_halfword_signed_data_transfer_execution_mode_error() -> DolrusError {
    DolrusError::new("arm7tdmi ARM halfword/signed data-transfer execution requires ARM state")
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode;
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
        halfword_value: u16,
        last_halfword_load_address: Option<u32>,
    }

    impl Arm7tdmiAlignedMemory for DefaultAccessMemory {
        fn load_byte(
            &mut self,
            _address: u32,
        ) -> Result<u8, DolrusError> {
            Ok(0)
        }

        fn load_halfword_aligned(
            &mut self,
            aligned_address: u32,
        ) -> Result<u16, DolrusError> {
            self.last_halfword_load_address = Some(aligned_address);
            Ok(self.halfword_value)
        }

        fn load_word_aligned(
            &mut self,
            _aligned_address: u32,
        ) -> Result<u32, DolrusError> {
            Ok(0)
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
    fn ignores_non_matching_and_invalid_mode_three_opcodes() {
        let mut register_file = ArmRegisterFile::default();
        let mut memory = RecordingMemory::default();

        let non_matching_outcome = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, 0xE3A0_0001).unwrap();
        let invalid_postindexed_outcome = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, 0xE0F2_13B4).unwrap();

        assert_eq!(non_matching_outcome, None);
        assert_eq!(invalid_postindexed_outcome, None);
        assert_eq!(memory.access_count, 0);
    }

    #[test]
    fn reports_condition_failures_without_mutating_registers_or_memory() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(5, 0x0200_0000).unwrap();
        register_file.write_register(6, 0x1111_1111).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x80,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, 0x0195_60D7).unwrap();

        assert_eq!(execution_outcome, Some(Arm7tdmiArmLoadStoreExecutionOutcome::ConditionFailed));
        assert_eq!(register_file.read_register(5).unwrap(), 0x0200_0000);
        assert_eq!(register_file.read_register(6).unwrap(), 0x1111_1111);
        assert_eq!(memory.access_count, 0);
    }

    #[test]
    fn executes_preindexed_halfword_loads_with_writeback() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x0000_1234,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, 0xE1F2_13B4).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegisterWithWriteback {
                register_index: 1,
                value: 0x0000_1234,
                base_register_index: 2,
                base_value: 0x0200_0034,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x0000_1234);
        assert_eq!(register_file.read_register(2).unwrap(), 0x0200_0034);
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Load {
                address: 0x0200_0034,
                access_width: Arm7tdmiMemoryAccessWidth::Halfword,
            })
        );
    }

    #[test]
    fn executes_signed_byte_loads_with_register_offsets() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(5, 0x0200_0000).unwrap();
        register_file.write_register(7, 3).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x0000_0080,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, 0xE195_60D7).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegister {
                register_index: 6,
                value: 0xFFFF_FF80,
            })
        );
        assert_eq!(register_file.read_register(6).unwrap(), 0xFFFF_FF80);
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Load {
                address: 0x0200_0003,
                access_width: Arm7tdmiMemoryAccessWidth::Byte,
            })
        );
    }

    #[test]
    fn executes_register_offset_mode_three_transfers_with_ignored_bits_eleven_through_eight() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(15, 0x0300_03E0).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x0000_8001,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, 0xE19F_07FF).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegister {
                register_index: 0,
                value: 0xFFFF_8001,
            })
        );
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Load {
                address: 0x0600_07C0,
                access_width: Arm7tdmiMemoryAccessWidth::Halfword,
            })
        );
    }

    #[test]
    fn executes_postindexed_halfword_stores_and_writes_back_after_the_store() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(3, 0x0300_0000).unwrap();
        register_file.write_register(4, 0x1234_5678).unwrap();
        register_file.write_register(5, 6).unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, 0xE003_40B5).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::StoreWithWriteback {
                base_register_index: 3,
                value: 0x02FF_FFFA,
            })
        );
        assert_eq!(register_file.read_register(3).unwrap(), 0x02FF_FFFA);
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Store {
                address: 0x0300_0000,
                access_width: Arm7tdmiMemoryAccessWidth::Halfword,
                value: 0x1234_5678,
            })
        );
    }

    #[test]
    fn stores_the_program_counter_plus_four_for_halfword_stores() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(0, 0x0200_0000).unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, 0xE1C0_F0B0).unwrap();

        assert_eq!(execution_outcome, Some(Arm7tdmiArmLoadStoreExecutionOutcome::Store));
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Store {
                address: 0x0200_0000,
                access_width: Arm7tdmiMemoryAccessWidth::Halfword,
                value: 0x0800_000C,
            })
        );
    }

    #[test]
    fn sign_extends_odd_address_signed_halfword_loads_using_default_arm7tdmi_rules() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(0, 0x0800_0001).unwrap();
        let mut memory = DefaultAccessMemory {
            halfword_value: 0x80F0,
            ..DefaultAccessMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, 0xE1D0_10F0).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegister {
                register_index: 1,
                value: 0xFFFF_FF80,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0xFFFF_FF80);
        assert_eq!(memory.last_halfword_load_address, Some(0x0800_0000));
    }

    #[test]
    fn applies_load_writeback_before_overwriting_the_same_destination_register() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(1, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x0000_CAFE,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, 0xE0D1_10B2).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegisterWithWriteback {
                register_index: 1,
                value: 0x0000_CAFE,
                base_register_index: 1,
                base_value: 0x0200_0002,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x0000_CAFE);
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Load {
                address: 0x0200_0000,
                access_width: Arm7tdmiMemoryAccessWidth::Halfword,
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

        let execution_outcome = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, 0xE1D0_F0B0).unwrap();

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

        let error = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, 0xE1F2_13B4).unwrap_err();

        assert_eq!(error.message(), "arm7tdmi ARM halfword/signed data-transfer execution requires ARM state");
    }
}
