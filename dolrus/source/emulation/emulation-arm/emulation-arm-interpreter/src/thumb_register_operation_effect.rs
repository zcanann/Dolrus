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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThumbRegisterOperationEffect {
    Alu {
        destination_register_index: usize,
        source_register_index: usize,
        operation: ThumbRegisterAluEffectOperation,
    },
    HighRegister {
        destination_register_index: usize,
        source_register_index: usize,
        operation: ThumbHighRegisterEffectOperation,
    },
    BranchExchange {
        register_index: usize,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThumbRegisterAluEffectOperation {
    And,
    ExclusiveOr,
    LogicalShiftLeft,
    LogicalShiftRight,
    ArithmeticShiftRight,
    AddWithCarry,
    SubtractWithCarry,
    RotateRight,
    Test,
    Negate,
    Compare,
    CompareNegative,
    Or,
    Multiply,
    BitClear,
    MoveNot,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThumbHighRegisterEffectOperation {
    Add,
    Compare,
    Move,
}

impl ThumbRegisterOperationEffect {
    pub fn from_opcode_bits(opcode: u16) -> Option<Self> {
        match decode_thumb_register_operation_opcode(opcode)? {
            ThumbRegisterOperationOpcode::Alu {
                destination_register_index,
                source_register_index,
                operation,
            } => Some(Self::Alu {
                destination_register_index,
                source_register_index,
                operation: ThumbRegisterAluEffectOperation::from_opcode_operation(operation),
            }),
            ThumbRegisterOperationOpcode::HighRegister {
                destination_register_index,
                source_register_index,
                operation,
            } => Some(Self::HighRegister {
                destination_register_index,
                source_register_index,
                operation: ThumbHighRegisterEffectOperation::from_opcode_operation(operation),
            }),
            ThumbRegisterOperationOpcode::BranchExchange { register_index } => Some(Self::BranchExchange { register_index }),
        }
    }

    pub fn apply(
        self,
        register_file: &mut ArmRegisterFile,
    ) -> Result<ThumbRegisterOperationExecutionOutcome, DolrusError> {
        if register_file.program_status_register().execution_mode() != ArmExecutionMode::Thumb {
            return Err(DolrusError::new("thumb register-operation opcode execution requires Thumb state"));
        }

        match self {
            Self::Alu {
                destination_register_index,
                source_register_index,
                operation,
            } => execute_thumb_register_alu_operation(register_file, destination_register_index, source_register_index, operation),
            Self::HighRegister {
                destination_register_index,
                source_register_index,
                operation,
            } => execute_thumb_high_register_operation(register_file, destination_register_index, source_register_index, operation),
            Self::BranchExchange { register_index } => execute_thumb_branch_exchange(register_file, register_index),
        }
    }
}

impl ThumbRegisterAluEffectOperation {
    const fn from_opcode_operation(operation: ThumbRegisterAluOperation) -> Self {
        match operation {
            ThumbRegisterAluOperation::And => Self::And,
            ThumbRegisterAluOperation::ExclusiveOr => Self::ExclusiveOr,
            ThumbRegisterAluOperation::LogicalShiftLeft => Self::LogicalShiftLeft,
            ThumbRegisterAluOperation::LogicalShiftRight => Self::LogicalShiftRight,
            ThumbRegisterAluOperation::ArithmeticShiftRight => Self::ArithmeticShiftRight,
            ThumbRegisterAluOperation::AddWithCarry => Self::AddWithCarry,
            ThumbRegisterAluOperation::SubtractWithCarry => Self::SubtractWithCarry,
            ThumbRegisterAluOperation::RotateRight => Self::RotateRight,
            ThumbRegisterAluOperation::Test => Self::Test,
            ThumbRegisterAluOperation::Negate => Self::Negate,
            ThumbRegisterAluOperation::Compare => Self::Compare,
            ThumbRegisterAluOperation::CompareNegative => Self::CompareNegative,
            ThumbRegisterAluOperation::Or => Self::Or,
            ThumbRegisterAluOperation::Multiply => Self::Multiply,
            ThumbRegisterAluOperation::BitClear => Self::BitClear,
            ThumbRegisterAluOperation::MoveNot => Self::MoveNot,
        }
    }
}

impl ThumbHighRegisterEffectOperation {
    const fn from_opcode_operation(operation: ThumbHighRegisterOperation) -> Self {
        match operation {
            ThumbHighRegisterOperation::Add => Self::Add,
            ThumbHighRegisterOperation::Compare => Self::Compare,
            ThumbHighRegisterOperation::Move => Self::Move,
        }
    }
}

fn execute_thumb_register_alu_operation(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    source_register_index: usize,
    operation: ThumbRegisterAluEffectOperation,
) -> Result<ThumbRegisterOperationExecutionOutcome, DolrusError> {
    let destination_value = register_file.read_register(destination_register_index)?;
    let source_value = register_file.read_register(source_register_index)?;

    match operation {
        ThumbRegisterAluEffectOperation::And => {
            let result_value = destination_value & source_value;
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluEffectOperation::ExclusiveOr => {
            let result_value = destination_value ^ source_value;
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluEffectOperation::LogicalShiftLeft => {
            execute_thumb_register_shift(register_file, destination_register_index, source_register_index, ArmShiftType::LogicalLeft)
        }
        ThumbRegisterAluEffectOperation::LogicalShiftRight => {
            execute_thumb_register_shift(register_file, destination_register_index, source_register_index, ArmShiftType::LogicalRight)
        }
        ThumbRegisterAluEffectOperation::ArithmeticShiftRight => {
            execute_thumb_register_shift(register_file, destination_register_index, source_register_index, ArmShiftType::ArithmeticRight)
        }
        ThumbRegisterAluEffectOperation::AddWithCarry => {
            let carry_in = register_file.program_status_register().carry();
            let result_value = destination_value
                .wrapping_add(source_value)
                .wrapping_add(u32::from(carry_in));

            let mut program_status_register = register_file.program_status_register();
            apply_arm_addition_flags_with_carry(&mut program_status_register, destination_value, source_value, carry_in, result_value);
            register_file.apply_cpsr(program_status_register)?;

            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluEffectOperation::SubtractWithCarry => {
            let borrow_in = !register_file.program_status_register().carry();
            let result_value = destination_value
                .wrapping_sub(source_value)
                .wrapping_sub(u32::from(borrow_in));

            let mut program_status_register = register_file.program_status_register();
            apply_arm_subtraction_flags_with_borrow(&mut program_status_register, destination_value, source_value, borrow_in, result_value);
            register_file.apply_cpsr(program_status_register)?;

            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluEffectOperation::RotateRight => {
            execute_thumb_register_shift(register_file, destination_register_index, source_register_index, ArmShiftType::RotateRight)
        }
        ThumbRegisterAluEffectOperation::Test => {
            let result_value = destination_value & source_value;
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            Ok(ThumbRegisterOperationExecutionOutcome::StatusOnly)
        }
        ThumbRegisterAluEffectOperation::Negate => {
            let result_value = 0_u32.wrapping_sub(source_value);

            let mut program_status_register = register_file.program_status_register();
            apply_arm_subtraction_flags(&mut program_status_register, 0, source_value, result_value);
            register_file.apply_cpsr(program_status_register)?;

            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluEffectOperation::Compare => {
            let result_value = destination_value.wrapping_sub(source_value);

            let mut program_status_register = register_file.program_status_register();
            apply_arm_subtraction_flags(&mut program_status_register, destination_value, source_value, result_value);
            register_file.apply_cpsr(program_status_register)?;

            Ok(ThumbRegisterOperationExecutionOutcome::StatusOnly)
        }
        ThumbRegisterAluEffectOperation::CompareNegative => {
            let result_value = destination_value.wrapping_add(source_value);

            let mut program_status_register = register_file.program_status_register();
            apply_arm_addition_flags(&mut program_status_register, destination_value, source_value, result_value);
            register_file.apply_cpsr(program_status_register)?;

            Ok(ThumbRegisterOperationExecutionOutcome::StatusOnly)
        }
        ThumbRegisterAluEffectOperation::Or => {
            let result_value = destination_value | source_value;
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluEffectOperation::Multiply => {
            let result_value = destination_value.wrapping_mul(source_value);
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluEffectOperation::BitClear => {
            let result_value = destination_value & !source_value;
            apply_thumb_negative_and_zero_only_flags(register_file, result_value)?;
            write_thumb_general_register_result(register_file, destination_register_index, result_value)
        }
        ThumbRegisterAluEffectOperation::MoveNot => {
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
    operation: ThumbHighRegisterEffectOperation,
) -> Result<ThumbRegisterOperationExecutionOutcome, DolrusError> {
    let destination_value = register_file.read_register(destination_register_index)?;
    let source_value = register_file.read_register(source_register_index)?;

    match operation {
        ThumbHighRegisterEffectOperation::Add => {
            let result_value = destination_value.wrapping_add(source_value);
            commit_thumb_high_register_result(register_file, destination_register_index, result_value)
        }
        ThumbHighRegisterEffectOperation::Compare => {
            let result_value = destination_value.wrapping_sub(source_value);

            let mut program_status_register = register_file.program_status_register();
            apply_arm_subtraction_flags(&mut program_status_register, destination_value, source_value, result_value);
            register_file.apply_cpsr(program_status_register)?;

            Ok(ThumbRegisterOperationExecutionOutcome::StatusOnly)
        }
        ThumbHighRegisterEffectOperation::Move => commit_thumb_high_register_result(register_file, destination_register_index, source_value),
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
