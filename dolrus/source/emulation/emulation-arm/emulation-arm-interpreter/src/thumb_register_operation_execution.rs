use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

use crate::arm_control_transfer_program_counter::{align_control_transfer_target_for_execution_mode, prepare_program_counter_for_control_transfer};
use crate::arm_data_processing_flag_updates::{
    apply_arm_addition_flags, apply_arm_addition_flags_with_carry, apply_arm_logical_flags, apply_arm_negative_and_zero_flags, apply_arm_subtraction_flags,
    apply_arm_subtraction_flags_with_borrow,
};
use crate::arm_shifted_register_operand::{ArmShiftAmount, ArmShiftType, ArmShiftedRegisterOperandSpec, evaluate_arm_shifted_register_operand};
use crate::thumb_register_operation_execution_outcome::ThumbRegisterOperationExecutionOutcome;
use crate::thumb_register_operation_opcode::{
    ThumbHighRegisterOperation, ThumbRegisterAluOperation, ThumbRegisterOperationOpcode, decode_thumb_register_operation_opcode,
};

pub fn try_execute_thumb_register_operation_opcode(
    register_file: &mut ArmRegisterFile,
    opcode: u16,
) -> Result<Option<ThumbRegisterOperationExecutionOutcome>, DolrusError> {
    let Some(register_operation_opcode) = decode_thumb_register_operation_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Thumb {
        return Err(thumb_register_operation_execution_mode_error());
    }

    let execution_outcome = match register_operation_opcode {
        ThumbRegisterOperationOpcode::Alu {
            destination_register_index,
            source_register_index,
            operation,
        } => execute_thumb_register_alu_operation(register_file, destination_register_index, source_register_index, operation)?,
        ThumbRegisterOperationOpcode::HighRegister {
            destination_register_index,
            source_register_index,
            operation,
        } => execute_thumb_high_register_operation(register_file, destination_register_index, source_register_index, operation)?,
        ThumbRegisterOperationOpcode::BranchExchange { register_index } => execute_thumb_branch_exchange(register_file, register_index)?,
    };

    Ok(Some(execution_outcome))
}

fn execute_thumb_register_alu_operation(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    source_register_index: usize,
    operation: ThumbRegisterAluOperation,
) -> Result<ThumbRegisterOperationExecutionOutcome, DolrusError> {
    let destination_value = register_file.read_register(destination_register_index)?;
    let source_value = register_file.read_register(source_register_index)?;

    match operation {
        ThumbRegisterAluOperation::And => {
            let result_value = destination_value & source_value;
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluOperation::ExclusiveOr => {
            let result_value = destination_value ^ source_value;
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluOperation::LogicalShiftLeft => {
            execute_thumb_register_shift(register_file, destination_register_index, source_register_index, ArmShiftType::LogicalLeft)
        }
        ThumbRegisterAluOperation::LogicalShiftRight => {
            execute_thumb_register_shift(register_file, destination_register_index, source_register_index, ArmShiftType::LogicalRight)
        }
        ThumbRegisterAluOperation::ArithmeticShiftRight => {
            execute_thumb_register_shift(register_file, destination_register_index, source_register_index, ArmShiftType::ArithmeticRight)
        }
        ThumbRegisterAluOperation::AddWithCarry => {
            let carry_in = register_file.program_status_register().carry();
            let result_value = destination_value
                .wrapping_add(source_value)
                .wrapping_add(u32::from(carry_in));

            let mut program_status_register = register_file.program_status_register();
            apply_arm_addition_flags_with_carry(&mut program_status_register, destination_value, source_value, carry_in, result_value);
            register_file.apply_cpsr(program_status_register)?;

            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluOperation::SubtractWithCarry => {
            let borrow_in = !register_file.program_status_register().carry();
            let result_value = destination_value
                .wrapping_sub(source_value)
                .wrapping_sub(u32::from(borrow_in));

            let mut program_status_register = register_file.program_status_register();
            apply_arm_subtraction_flags_with_borrow(&mut program_status_register, destination_value, source_value, borrow_in, result_value);
            register_file.apply_cpsr(program_status_register)?;

            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluOperation::RotateRight => {
            execute_thumb_register_shift(register_file, destination_register_index, source_register_index, ArmShiftType::RotateRight)
        }
        ThumbRegisterAluOperation::Test => {
            let result_value = destination_value & source_value;
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            Ok(ThumbRegisterOperationExecutionOutcome::StatusOnly)
        }
        ThumbRegisterAluOperation::Negate => {
            let result_value = 0_u32.wrapping_sub(source_value);

            let mut program_status_register = register_file.program_status_register();
            apply_arm_subtraction_flags(&mut program_status_register, 0, source_value, result_value);
            register_file.apply_cpsr(program_status_register)?;

            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluOperation::Compare => {
            let result_value = destination_value.wrapping_sub(source_value);

            let mut program_status_register = register_file.program_status_register();
            apply_arm_subtraction_flags(&mut program_status_register, destination_value, source_value, result_value);
            register_file.apply_cpsr(program_status_register)?;

            Ok(ThumbRegisterOperationExecutionOutcome::StatusOnly)
        }
        ThumbRegisterAluOperation::CompareNegative => {
            let result_value = destination_value.wrapping_add(source_value);

            let mut program_status_register = register_file.program_status_register();
            apply_arm_addition_flags(&mut program_status_register, destination_value, source_value, result_value);
            register_file.apply_cpsr(program_status_register)?;

            Ok(ThumbRegisterOperationExecutionOutcome::StatusOnly)
        }
        ThumbRegisterAluOperation::Or => {
            let result_value = destination_value | source_value;
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluOperation::Multiply => {
            let result_value = destination_value.wrapping_mul(source_value);
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluOperation::BitClear => {
            let result_value = destination_value & !source_value;
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluOperation::MoveNot => {
            let result_value = !source_value;
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
    }
}

fn execute_thumb_register_shift(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    shift_register_index: usize,
    shift_type: ArmShiftType,
) -> Result<ThumbRegisterOperationExecutionOutcome, DolrusError> {
    let shifted_operand = evaluate_arm_shifted_register_operand(
        register_file,
        ArmShiftedRegisterOperandSpec {
            source_register_index: destination_register_index,
            shift_type,
            shift_amount: ArmShiftAmount::Register(shift_register_index),
        },
    )?;

    let mut program_status_register = register_file.program_status_register();
    apply_arm_logical_flags(&mut program_status_register, shifted_operand.value, shifted_operand.carry_out);
    register_file.apply_cpsr(program_status_register)?;

    write_thumb_general_register_result(register_file, destination_register_index, shifted_operand.value)
}

fn execute_thumb_high_register_operation(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    source_register_index: usize,
    operation: ThumbHighRegisterOperation,
) -> Result<ThumbRegisterOperationExecutionOutcome, DolrusError> {
    let destination_value = register_file.read_register(destination_register_index)?;
    let source_value = register_file.read_register(source_register_index)?;

    match operation {
        ThumbHighRegisterOperation::Add => {
            let result_value = destination_value.wrapping_add(source_value);
            commit_thumb_high_register_result(register_file, destination_register_index, result_value)
        }
        ThumbHighRegisterOperation::Compare => {
            let result_value = destination_value.wrapping_sub(source_value);

            let mut program_status_register = register_file.program_status_register();
            apply_arm_subtraction_flags(&mut program_status_register, destination_value, source_value, result_value);
            register_file.apply_cpsr(program_status_register)?;

            Ok(ThumbRegisterOperationExecutionOutcome::StatusOnly)
        }
        ThumbHighRegisterOperation::Move => commit_thumb_high_register_result(register_file, destination_register_index, source_value),
    }
}

fn commit_thumb_high_register_result(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    result_value: u32,
) -> Result<ThumbRegisterOperationExecutionOutcome, DolrusError> {
    if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        let target_execution_mode = register_file.program_status_register().execution_mode();
        let target_instruction_address = align_control_transfer_target_for_execution_mode(result_value, target_execution_mode);
        prepare_program_counter_for_control_transfer(register_file, target_instruction_address, target_execution_mode)?;

        return Ok(ThumbRegisterOperationExecutionOutcome::ProgramCounterWrite {
            target_instruction_address,
            target_execution_mode,
        });
    }

    register_file.write_register(destination_register_index, result_value)?;
    Ok(ThumbRegisterOperationExecutionOutcome::RegisterWrite {
        register_index: destination_register_index,
    })
}

fn execute_thumb_branch_exchange(
    register_file: &mut ArmRegisterFile,
    register_index: usize,
) -> Result<ThumbRegisterOperationExecutionOutcome, DolrusError> {
    let branch_register_value = register_file.read_register(register_index)?;
    let target_execution_mode = if branch_register_value & 1 == 0 {
        ArmExecutionMode::Arm
    } else {
        ArmExecutionMode::Thumb
    };
    let target_instruction_address = align_control_transfer_target_for_execution_mode(branch_register_value, target_execution_mode);

    let mut program_status_register = register_file.program_status_register();
    program_status_register.set_execution_mode(target_execution_mode);
    register_file.apply_cpsr(program_status_register)?;
    prepare_program_counter_for_control_transfer(register_file, target_instruction_address, target_execution_mode)?;

    Ok(ThumbRegisterOperationExecutionOutcome::BranchTaken {
        target_instruction_address,
        target_execution_mode,
    })
}

fn write_thumb_general_register_result(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    result_value: u32,
) -> Result<ThumbRegisterOperationExecutionOutcome, DolrusError> {
    register_file.write_register(destination_register_index, result_value)?;
    Ok(ThumbRegisterOperationExecutionOutcome::RegisterWrite {
        register_index: destination_register_index,
    })
}

fn apply_thumb_negative_and_zero_only_flags(
    register_file: &mut ArmRegisterFile,
    result_value: u32,
) -> Result<(), DolrusError> {
    let mut program_status_register = register_file.program_status_register();
    apply_arm_negative_and_zero_flags(&mut program_status_register, result_value);
    register_file.apply_cpsr(program_status_register)
}

fn thumb_register_operation_execution_mode_error() -> DolrusError {
    DolrusError::new("thumb register-operation opcode execution requires Thumb state")
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::try_execute_thumb_register_operation_opcode;
    use crate::thumb_register_operation_execution_outcome::ThumbRegisterOperationExecutionOutcome;

    #[test]
    fn ignores_non_matching_or_unsupported_opcodes() {
        let mut register_file = thumb_register_file();

        let literal_load_execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4800).unwrap();
        let invalid_branch_exchange_execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4780).unwrap();

        assert_eq!(literal_load_execution_outcome, None);
        assert_eq!(invalid_branch_exchange_execution_outcome, None);
    }

    #[test]
    fn executes_register_logical_shift_left_and_preserves_existing_carry_when_the_shift_amount_is_zero() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0x1234_5678).unwrap();
        register_file.write_register(2, 0).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4091).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::RegisterWrite { register_index: 1 })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x1234_5678);
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_add_with_carry_and_updates_arithmetic_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0x7FFF_FFFF).unwrap();
        register_file.write_register(2, 0).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4151).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::RegisterWrite { register_index: 1 })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x8000_0000);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(!register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_subtract_with_carry_using_the_inverted_carry_as_a_borrow() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(false);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0x8000_0000).unwrap();
        register_file.write_register(2, 0).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4191).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::RegisterWrite { register_index: 1 })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x7FFF_FFFF);
        assert!(!register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_test_as_a_status_only_operation_and_preserves_carry_and_overflow() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0x8000_0000).unwrap();
        register_file.write_register(2, 0x8000_0001).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4211).unwrap();

        assert_eq!(execution_outcome, Some(ThumbRegisterOperationExecutionOutcome::StatusOnly));
        assert_eq!(register_file.read_register(1).unwrap(), 0x8000_0000);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_multiply_and_updates_only_negative_and_zero_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(1, 0x4000_0000).unwrap();
        register_file.write_register(2, 2).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4351).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::RegisterWrite { register_index: 1 })
        );
        assert_eq!(register_file.read_register(1).unwrap(), 0x8000_0000);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_high_register_add_without_touching_condition_flags() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_negative(true);
        program_status_register.set_carry(true);
        program_status_register.set_overflow(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(8, 1).unwrap();
        register_file.write_register(1, 2).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4488).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::RegisterWrite { register_index: 8 })
        );
        assert_eq!(register_file.read_register(8).unwrap(), 3);
        assert!(register_file.program_status_register().negative());
        assert!(!register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_high_register_compare_as_a_status_only_operation() {
        let mut register_file = thumb_register_file();
        register_file.write_register(8, 1).unwrap();
        register_file.write_register(9, 1).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x45C8).unwrap();

        assert_eq!(execution_outcome, Some(ThumbRegisterOperationExecutionOutcome::StatusOnly));
        assert_eq!(register_file.read_register(8).unwrap(), 1);
        assert!(!register_file.program_status_register().negative());
        assert!(register_file.program_status_register().zero());
        assert!(register_file.program_status_register().carry());
        assert!(!register_file.program_status_register().overflow());
    }

    #[test]
    fn executes_high_register_move_to_program_counter_and_keeps_thumb_state() {
        let mut register_file = thumb_register_file();
        register_file.write_register(8, 0x0800_0101).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x46C7).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::ProgramCounterWrite {
                target_instruction_address: 0x0800_0100,
                target_execution_mode: ArmExecutionMode::Thumb,
            })
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0104
        );
    }

    #[test]
    fn executes_branch_exchange_and_switches_to_arm_state() {
        let mut register_file = thumb_register_file();
        register_file.write_register(8, 0x0800_0100).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4740).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_0100,
                target_execution_mode: ArmExecutionMode::Arm,
            })
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0108
        );
    }

    #[test]
    fn executes_branch_exchange_to_arm_state_on_a_word_aligned_target() {
        let mut register_file = thumb_register_file();
        register_file.write_register(8, 0x0300_01C2).unwrap();

        let execution_outcome = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4740).unwrap();

        assert_eq!(
            execution_outcome,
            Some(ThumbRegisterOperationExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0300_01C0,
                target_execution_mode: ArmExecutionMode::Arm,
            })
        );
        assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0300_01C8
        );
    }

    #[test]
    fn rejects_execution_from_arm_state() {
        let mut register_file = ArmRegisterFile::default();

        let error = try_execute_thumb_register_operation_opcode(&mut register_file, 0x4011).unwrap_err();

        assert_eq!(error.message(), "thumb register-operation opcode execution requires Thumb state");
    }

    fn thumb_register_file() -> ArmRegisterFile {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
    }
}
