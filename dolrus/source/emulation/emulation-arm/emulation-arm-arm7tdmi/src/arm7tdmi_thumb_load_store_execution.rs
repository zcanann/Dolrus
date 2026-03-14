use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

use crate::arm7tdmi_thumb_load_store_execution_outcome::Arm7tdmiThumbLoadStoreExecutionOutcome;
use crate::arm7tdmi_thumb_load_store_opcode::{Arm7tdmiThumbLoadStoreOpcode, Arm7tdmiThumbLoadStoreOperation, decode_arm7tdmi_thumb_load_store_opcode};
use crate::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

const THUMB_LITERAL_LOAD_BASE_ADDRESS_MASK: u32 = 0xFFFF_FFFC;

pub fn try_execute_arm7tdmi_thumb_load_store_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u16,
) -> Result<Option<Arm7tdmiThumbLoadStoreExecutionOutcome>, DolrusError> {
    let Some(load_store_opcode) = decode_arm7tdmi_thumb_load_store_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Thumb {
        return Err(arm7tdmi_thumb_load_store_execution_mode_error());
    }

    let execution_outcome = match load_store_opcode {
        Arm7tdmiThumbLoadStoreOpcode::LiteralLoad {
            destination_register_index,
            immediate_offset,
        } => execute_thumb_literal_load(register_file, memory, destination_register_index, immediate_offset)?,
        Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            base_register_index,
            offset_register_index,
            data_register_index,
            operation,
        } => execute_thumb_register_offset_load_store(
            register_file,
            memory,
            base_register_index,
            offset_register_index,
            data_register_index,
            operation,
        )?,
        Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            base_register_index,
            data_register_index,
            immediate_offset,
            operation,
        } => execute_thumb_immediate_offset_load_store(register_file, memory, base_register_index, data_register_index, immediate_offset, operation)?,
    };

    Ok(Some(execution_outcome))
}

fn execute_thumb_literal_load(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    destination_register_index: usize,
    immediate_offset: u32,
) -> Result<Arm7tdmiThumbLoadStoreExecutionOutcome, DolrusError> {
    let program_counter_value = register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
    let literal_address = (program_counter_value & THUMB_LITERAL_LOAD_BASE_ADDRESS_MASK).wrapping_add(immediate_offset);
    execute_thumb_load_store_at_address(
        register_file,
        memory,
        literal_address,
        destination_register_index,
        Arm7tdmiThumbLoadStoreOperation::LoadWord,
    )
}

fn execute_thumb_register_offset_load_store(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    base_register_index: usize,
    offset_register_index: usize,
    data_register_index: usize,
    operation: Arm7tdmiThumbLoadStoreOperation,
) -> Result<Arm7tdmiThumbLoadStoreExecutionOutcome, DolrusError> {
    let base_address = register_file.read_register(base_register_index)?;
    let offset_value = register_file.read_register(offset_register_index)?;
    let target_address = base_address.wrapping_add(offset_value);

    execute_thumb_load_store_at_address(register_file, memory, target_address, data_register_index, operation)
}

fn execute_thumb_immediate_offset_load_store(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    base_register_index: usize,
    data_register_index: usize,
    immediate_offset: u32,
    operation: Arm7tdmiThumbLoadStoreOperation,
) -> Result<Arm7tdmiThumbLoadStoreExecutionOutcome, DolrusError> {
    let base_address = register_file.read_register(base_register_index)?;
    let target_address = base_address.wrapping_add(immediate_offset);

    execute_thumb_load_store_at_address(register_file, memory, target_address, data_register_index, operation)
}

fn execute_thumb_load_store_at_address(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    target_address: u32,
    data_register_index: usize,
    operation: Arm7tdmiThumbLoadStoreOperation,
) -> Result<Arm7tdmiThumbLoadStoreExecutionOutcome, DolrusError> {
    match operation {
        Arm7tdmiThumbLoadStoreOperation::StoreWord => {
            let stored_value = register_file.read_register(data_register_index)?;
            memory.store(target_address, Arm7tdmiMemoryAccessWidth::Word, stored_value)?;
            Ok(Arm7tdmiThumbLoadStoreExecutionOutcome::Store)
        }
        Arm7tdmiThumbLoadStoreOperation::StoreByte => {
            let stored_value = register_file.read_register(data_register_index)?;
            memory.store(target_address, Arm7tdmiMemoryAccessWidth::Byte, stored_value)?;
            Ok(Arm7tdmiThumbLoadStoreExecutionOutcome::Store)
        }
        Arm7tdmiThumbLoadStoreOperation::StoreHalfword => {
            let stored_value = register_file.read_register(data_register_index)?;
            memory.store(target_address, Arm7tdmiMemoryAccessWidth::Halfword, stored_value)?;
            Ok(Arm7tdmiThumbLoadStoreExecutionOutcome::Store)
        }
        Arm7tdmiThumbLoadStoreOperation::LoadWord => {
            let loaded_value = memory.load(target_address, Arm7tdmiMemoryAccessWidth::Word)?;
            write_thumb_loaded_value(register_file, data_register_index, loaded_value)
        }
        Arm7tdmiThumbLoadStoreOperation::LoadByte => {
            let loaded_value = memory.load(target_address, Arm7tdmiMemoryAccessWidth::Byte)?;
            write_thumb_loaded_value(register_file, data_register_index, loaded_value)
        }
        Arm7tdmiThumbLoadStoreOperation::LoadHalfword => {
            let loaded_value = memory.load(target_address, Arm7tdmiMemoryAccessWidth::Halfword)?;
            write_thumb_loaded_value(register_file, data_register_index, loaded_value)
        }
        Arm7tdmiThumbLoadStoreOperation::LoadSignedByte => {
            let loaded_byte = memory.load(target_address, Arm7tdmiMemoryAccessWidth::Byte)? as u8;
            write_thumb_loaded_value(register_file, data_register_index, sign_extend_byte(loaded_byte))
        }
        Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword => {
            let loaded_halfword = memory.load(target_address, Arm7tdmiMemoryAccessWidth::Halfword)?;
            let loaded_value = if target_address & 1 != 0 {
                sign_extend_byte(loaded_halfword as u8)
            } else {
                sign_extend_halfword(loaded_halfword as u16)
            };
            write_thumb_loaded_value(register_file, data_register_index, loaded_value)
        }
    }
}

fn write_thumb_loaded_value(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    loaded_value: u32,
) -> Result<Arm7tdmiThumbLoadStoreExecutionOutcome, DolrusError> {
    register_file.write_register(destination_register_index, loaded_value)?;
    Ok(Arm7tdmiThumbLoadStoreExecutionOutcome::LoadRegister {
        register_index: destination_register_index,
        value: loaded_value,
    })
}

fn sign_extend_byte(value: u8) -> u32 {
    i32::from(value as i8) as u32
}

fn sign_extend_halfword(value: u16) -> u32 {
    i32::from(value as i16) as u32
}

fn arm7tdmi_thumb_load_store_execution_mode_error() -> DolrusError {
    DolrusError::new("arm7tdmi Thumb load/store execution requires Thumb state")
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::try_execute_arm7tdmi_thumb_load_store_opcode;
    use crate::arm7tdmi_default_memory_access::{Arm7tdmiAlignedMemory, load_arm7tdmi_default_memory, store_arm7tdmi_default_memory};
    use crate::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbLoadStoreExecutionOutcome};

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
        halfword_value: u16,
        last_word_load_address: Option<u32>,
        last_halfword_load_address: Option<u32>,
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
            aligned_address: u32,
        ) -> Result<u16, DolrusError> {
            self.last_halfword_load_address = Some(aligned_address);
            Ok(self.halfword_value)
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
    fn ignores_non_matching_thumb_load_store_opcodes() {
        let mut register_file = thumb_register_file();
        let mut memory = RecordingMemory::default();

        let register_alu_execution_outcome = try_execute_arm7tdmi_thumb_load_store_opcode(&mut register_file, &mut memory, 0x4011).unwrap();
        let immediate_offset_execution_outcome = try_execute_arm7tdmi_thumb_load_store_opcode(&mut register_file, &mut memory, 0xA800).unwrap();

        assert_eq!(register_alu_execution_outcome, None);
        assert_eq!(immediate_offset_execution_outcome, None);
        assert_eq!(memory.access_count, 0);
    }

    #[test]
    fn executes_literal_loads_with_a_word_aligned_program_counter_base() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0006)
            .unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x1234_5678,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_thumb_load_store_opcode(&mut register_file, &mut memory, 0x4902).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbLoadStoreExecutionOutcome::LoadRegister {
                register_index: 1,
                value: 0x1234_5678,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x1234_5678);
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Load {
                address: 0x0800_000C,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
            })
        );
    }

    #[test]
    fn executes_register_offset_word_loads_with_default_arm7tdmi_rotation_rules() {
        let mut register_file = thumb_register_file();
        register_file.write_register(2, 0x0800_0000).unwrap();
        register_file.write_register(3, 1).unwrap();
        let mut memory = DefaultAccessMemory {
            word_value: 0x1122_3344,
            ..DefaultAccessMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_thumb_load_store_opcode(&mut register_file, &mut memory, 0x58D1).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbLoadStoreExecutionOutcome::LoadRegister {
                register_index: 1,
                value: 0x4411_2233,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x4411_2233);
        assert_eq!(memory.last_word_load_address, Some(0x0800_0000));
    }

    #[test]
    fn executes_immediate_offset_word_loads_with_scaled_offsets_and_default_arm7tdmi_rotation_rules() {
        let mut register_file = thumb_register_file();
        register_file.write_register(2, 0x0800_0001).unwrap();
        let mut memory = DefaultAccessMemory {
            word_value: 0x1122_3344,
            ..DefaultAccessMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_thumb_load_store_opcode(&mut register_file, &mut memory, 0x6851).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbLoadStoreExecutionOutcome::LoadRegister {
                register_index: 1,
                value: 0x4411_2233,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x4411_2233);
        assert_eq!(memory.last_word_load_address, Some(0x0800_0004));
    }

    #[test]
    fn executes_register_offset_byte_stores_without_touching_condition_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_negative(true);
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0xABCD_EF12).unwrap();
        register_file.write_register(2, 0x0200_0000).unwrap();
        register_file.write_register(3, 4).unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_thumb_load_store_opcode(&mut register_file, &mut memory, 0x54D1).unwrap();

        assert_eq!(execution_outcome, Some(Arm7tdmiThumbLoadStoreExecutionOutcome::Store));
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Store {
                address: 0x0200_0004,
                access_width: Arm7tdmiMemoryAccessWidth::Byte,
                value: 0xABCD_EF12,
            })
        );
    }

    #[test]
    fn executes_immediate_offset_halfword_stores_without_touching_condition_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_negative(true);
        program_status_register.set_zero(true);
        program_status_register.set_carry(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0xABCD_EF12).unwrap();
        register_file.write_register(2, 0x0200_0000).unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_thumb_load_store_opcode(&mut register_file, &mut memory, 0x80D1).unwrap();

        assert_eq!(execution_outcome, Some(Arm7tdmiThumbLoadStoreExecutionOutcome::Store));
        assert!(register_file.program_status_register().negative());
        assert!(register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Store {
                address: 0x0200_0006,
                access_width: Arm7tdmiMemoryAccessWidth::Halfword,
                value: 0xABCD_EF12,
            })
        );
    }

    #[test]
    fn executes_signed_halfword_loads_from_odd_addresses_as_signed_bytes() {
        let mut register_file = thumb_register_file();
        register_file.write_register(2, 0x0800_0000).unwrap();
        register_file.write_register(3, 1).unwrap();
        let mut memory = DefaultAccessMemory {
            halfword_value: 0x80F0,
            ..DefaultAccessMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_thumb_load_store_opcode(&mut register_file, &mut memory, 0x5ED1).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbLoadStoreExecutionOutcome::LoadRegister {
                register_index: 1,
                value: 0xFFFF_FF80,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0xFFFF_FF80);
        assert_eq!(memory.last_halfword_load_address, Some(0x0800_0000));
    }

    #[test]
    fn executes_stack_pointer_relative_word_loads() {
        let mut register_file = thumb_register_file();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7F01)
            .unwrap();
        let mut memory = DefaultAccessMemory {
            word_value: 0x1122_3344,
            ..DefaultAccessMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_thumb_load_store_opcode(&mut register_file, &mut memory, 0x9902).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbLoadStoreExecutionOutcome::LoadRegister {
                register_index: 1,
                value: 0x4411_2233,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x4411_2233);
        assert_eq!(memory.last_word_load_address, Some(0x0300_7F08));
    }

    #[test]
    fn executes_stack_pointer_relative_word_stores_without_touching_condition_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_negative(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0200_0004)
            .unwrap();
        register_file.write_register(2, 0xCAFE_BABE).unwrap();
        let mut memory = RecordingMemory::default();

        let execution_outcome = try_execute_arm7tdmi_thumb_load_store_opcode(&mut register_file, &mut memory, 0x9203).unwrap();

        assert_eq!(execution_outcome, Some(Arm7tdmiThumbLoadStoreExecutionOutcome::Store));
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
        assert_eq!(
            memory.last_access,
            Some(RecordedMemoryAccess::Store {
                address: 0x0200_0010,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
                value: 0xCAFE_BABE,
            })
        );
    }

    #[test]
    fn rejects_execution_from_arm_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut memory = RecordingMemory::default();

        let error = try_execute_arm7tdmi_thumb_load_store_opcode(&mut register_file, &mut memory, 0x4902).unwrap_err();

        assert_eq!(error.message(), "arm7tdmi Thumb load/store execution requires Thumb state");
    }

    fn thumb_register_file() -> ArmRegisterFile {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
    }
}
