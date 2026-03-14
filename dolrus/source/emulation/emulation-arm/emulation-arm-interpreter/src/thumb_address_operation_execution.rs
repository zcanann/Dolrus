use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

use crate::thumb_address_operation_execution_outcome::ThumbAddressOperationExecutionOutcome;
use crate::thumb_address_operation_opcode::{ThumbAddressOperationOpcode, decode_thumb_address_operation_opcode};

const THUMB_PROGRAM_COUNTER_RELATIVE_BASE_MASK: u32 = 0xFFFF_FFFC;

pub fn try_execute_thumb_address_operation_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u16,
) -> Result<Option<ThumbAddressOperationExecutionOutcome>, DolrusError> {
    let Some(address_operation_opcode) = decode_thumb_address_operation_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Thumb {
        return Err(thumb_address_operation_execution_mode_error());
    }

    let execution_outcome = match address_operation_opcode {
        ThumbAddressOperationOpcode::AddToRegister {
            destination_register_index,
            base_register_index,
            immediate_offset,
        } => execute_thumb_add_to_register(register_file, destination_register_index, base_register_index, immediate_offset)?,
        ThumbAddressOperationOpcode::AdjustStackPointer { subtract, immediate_offset } => {
            execute_thumb_adjust_stack_pointer(register_file, subtract, immediate_offset)?
        }
    };

    Ok(Some(execution_outcome))
}

fn execute_thumb_add_to_register(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    base_register_index: usize,
    immediate_offset: u32,
) -> Result<ThumbAddressOperationExecutionOutcome, DolrusError> {
    let base_value = register_file.read_register(base_register_index)?;
    let resolved_base_value = if base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        base_value & THUMB_PROGRAM_COUNTER_RELATIVE_BASE_MASK
    } else {
        base_value
    };
    let result_value = resolved_base_value.wrapping_add(immediate_offset);

    write_thumb_address_result(register_file, destination_register_index, result_value)
}

fn execute_thumb_adjust_stack_pointer(
    register_file: &mut ArmRegisterFile,
    subtract: bool,
    immediate_offset: u32,
) -> Result<ThumbAddressOperationExecutionOutcome, DolrusError> {
    let stack_pointer_value = register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?;
    let result_value = if subtract {
        stack_pointer_value.wrapping_sub(immediate_offset)
    } else {
        stack_pointer_value.wrapping_add(immediate_offset)
    };

    write_thumb_address_result(register_file, ARM_STACK_POINTER_REGISTER_INDEX, result_value)
}

fn write_thumb_address_result(
    register_file: &mut ArmRegisterFile,
    register_index: usize,
    value: u32,
) -> Result<ThumbAddressOperationExecutionOutcome, DolrusError> {
    register_file.write_register(register_index, value)?;
    Ok(ThumbAddressOperationExecutionOutcome::RegisterWrite { register_index, value })
}

fn thumb_address_operation_execution_mode_error() -> DolrusError {
    DolrusError::new("thumb address-operation opcode execution requires Thumb state")
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::try_execute_thumb_address_operation_opcode;
    use crate::thumb_address_operation_execution_outcome::ThumbAddressOperationExecutionOutcome;

    #[test]
    fn ignores_non_matching_thumb_address_operation_opcodes() {
        let mut register_file = thumb_register_file();

        let literal_load_execution_outcome = try_execute_thumb_address_operation_opcode(&mut register_file, 0x4800).unwrap();
        let push_execution_outcome = try_execute_thumb_address_operation_opcode(&mut register_file, 0xB400).unwrap();

        assert_eq!(literal_load_execution_outcome, None);
        assert_eq!(push_execution_outcome, None);
    }

    #[test]
    fn executes_program_counter_relative_adds_with_a_word_aligned_base_without_touching_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0006)
            .unwrap();

        let execution_outcome = try_execute_thumb_address_operation_opcode(&mut register_file, 0xA102).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbAddressOperationExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0x0800_000C,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x0800_000C);
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_stack_pointer_relative_adds_without_touching_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_negative(true);
        program_status_register.set_zero(true);
        program_status_register.set_carry(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7F01)
            .unwrap();

        let execution_outcome = try_execute_thumb_address_operation_opcode(&mut register_file, 0xA902).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbAddressOperationExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0x0300_7F09,
            })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x0300_7F09);
        assert!(register_file.program_status_register().negative());
        assert!(register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_stack_pointer_add_immediates_without_touching_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7F00)
            .unwrap();

        let execution_outcome = try_execute_thumb_address_operation_opcode(&mut register_file, 0xB003).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbAddressOperationExecutionOutcome::RegisterWrite {
                register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                value: 0x0300_7F0C,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7F0C
        );
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_stack_pointer_subtract_immediates_without_touching_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_negative(true);
        program_status_register.set_carry(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7F08)
            .unwrap();

        let execution_outcome = try_execute_thumb_address_operation_opcode(&mut register_file, 0xB082).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbAddressOperationExecutionOutcome::RegisterWrite {
                register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                value: 0x0300_7F00,
            })
        );
        assert_eq!(
            register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_7F00
        );
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
    }

    #[test]
    fn rejects_execution_from_arm_state() {
        let mut register_file = ArmRegisterFile::default();

        let error = try_execute_thumb_address_operation_opcode(&mut register_file, 0xA102).unwrap_err();

        assert_eq!(error.message(), "thumb address-operation opcode execution requires Thumb state");
    }

    fn thumb_register_file() -> ArmRegisterFile {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
    }
}
