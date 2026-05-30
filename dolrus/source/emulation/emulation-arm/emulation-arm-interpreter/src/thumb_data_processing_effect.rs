use common_errors::DolrusError;
use emulation_arm_core::{ArmExecutionMode, ArmRegisterFile};

use crate::arm_data_processing_flag_updates::{
    apply_arm_addition_flags, apply_arm_logical_flags, apply_arm_negative_and_zero_flags, apply_arm_subtraction_flags,
};
use crate::arm_shifted_register_operand::{ArmShiftedRegisterOperandSpec, evaluate_arm_shifted_register_operand};
use crate::thumb_data_processing_execution_outcome::ThumbDataProcessingExecutionOutcome;
use crate::thumb_data_processing_opcode::{
    ThumbAddSubtractSecondOperand, ThumbDataProcessingOpcode, ThumbImmediateDataProcessingOperation, decode_thumb_data_processing_opcode,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThumbDataProcessingEffect {
    ShiftByImmediate {
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    AddSubtract {
        source_register_index: usize,
        destination_register_index: usize,
        second_operand: ThumbAddSubtractSecondOperand,
        subtract: bool,
    },
    MoveImmediate {
        register_index: usize,
        immediate: u8,
    },
    CompareImmediate {
        register_index: usize,
        immediate: u8,
    },
    AddImmediate {
        register_index: usize,
        immediate: u8,
    },
    SubtractImmediate {
        register_index: usize,
        immediate: u8,
    },
}

impl ThumbDataProcessingEffect {
    pub fn from_opcode_bits(opcode: u16) -> Option<Self> {
        match decode_thumb_data_processing_opcode(opcode)? {
            ThumbDataProcessingOpcode::ShiftByImmediate {
                destination_register_index,
                shifted_operand_spec,
            } => Some(Self::ShiftByImmediate {
                destination_register_index,
                shifted_operand_spec,
            }),
            ThumbDataProcessingOpcode::AddSubtract {
                source_register_index,
                destination_register_index,
                second_operand,
                subtract,
            } => Some(Self::AddSubtract {
                source_register_index,
                destination_register_index,
                second_operand,
                subtract,
            }),
            ThumbDataProcessingOpcode::Immediate {
                register_index,
                immediate,
                operation,
            } => match operation {
                ThumbImmediateDataProcessingOperation::Move => Some(Self::MoveImmediate { register_index, immediate }),
                ThumbImmediateDataProcessingOperation::Compare => Some(Self::CompareImmediate { register_index, immediate }),
                ThumbImmediateDataProcessingOperation::Add => Some(Self::AddImmediate { register_index, immediate }),
                ThumbImmediateDataProcessingOperation::Subtract => Some(Self::SubtractImmediate { register_index, immediate }),
            },
        }
    }

    pub fn apply(
        self,
        register_file: &mut ArmRegisterFile,
    ) -> Result<ThumbDataProcessingExecutionOutcome, DolrusError> {
        if register_file.program_status_register().execution_mode() != ArmExecutionMode::Thumb {
            return Err(DolrusError::new("thumb data-processing opcode execution requires Thumb state"));
        }

        match self {
            Self::ShiftByImmediate {
                destination_register_index,
                shifted_operand_spec,
            } => {
                let shifted_operand = evaluate_arm_shifted_register_operand(register_file, shifted_operand_spec)?;
                let mut program_status_register = register_file.program_status_register();
                apply_arm_logical_flags(&mut program_status_register, shifted_operand.value, shifted_operand.carry_out);
                register_file.apply_cpsr(program_status_register)?;
                register_file.write_register(destination_register_index, shifted_operand.value)?;

                Ok(ThumbDataProcessingExecutionOutcome::RegisterWrite {
                    register_index: destination_register_index,
                    value: shifted_operand.value,
                })
            }
            Self::AddSubtract {
                source_register_index,
                destination_register_index,
                second_operand,
                subtract,
            } => {
                let left_operand = register_file.read_register(source_register_index)?;
                let right_operand = resolve_add_subtract_second_operand(register_file, second_operand)?;
                let result_value = if subtract {
                    left_operand.wrapping_sub(right_operand)
                } else {
                    left_operand.wrapping_add(right_operand)
                };

                let mut program_status_register = register_file.program_status_register();
                if subtract {
                    apply_arm_subtraction_flags(&mut program_status_register, left_operand, right_operand, result_value);
                } else {
                    apply_arm_addition_flags(&mut program_status_register, left_operand, right_operand, result_value);
                }
                register_file.apply_cpsr(program_status_register)?;
                register_file.write_register(destination_register_index, result_value)?;

                Ok(ThumbDataProcessingExecutionOutcome::RegisterWrite {
                    register_index: destination_register_index,
                    value: result_value,
                })
            }
            Self::MoveImmediate { register_index, immediate } => {
                let immediate_value = u32::from(immediate);
                let mut program_status_register = register_file.program_status_register();
                apply_arm_negative_and_zero_flags(&mut program_status_register, immediate_value);
                register_file.apply_cpsr(program_status_register)?;
                register_file.write_register(register_index, immediate_value)?;

                Ok(ThumbDataProcessingExecutionOutcome::RegisterWrite {
                    register_index,
                    value: immediate_value,
                })
            }
            Self::CompareImmediate { register_index, immediate } => {
                apply_thumb_compare_immediate_effect(register_file, register_index, immediate)?;
                Ok(ThumbDataProcessingExecutionOutcome::StatusOnly)
            }
            Self::AddImmediate { register_index, immediate } => {
                let immediate_value = u32::from(immediate);
                let left_operand = register_file.read_register(register_index)?;
                let result_value = left_operand.wrapping_add(immediate_value);

                let mut program_status_register = register_file.program_status_register();
                apply_arm_addition_flags(&mut program_status_register, left_operand, immediate_value, result_value);
                register_file.apply_cpsr(program_status_register)?;
                register_file.write_register(register_index, result_value)?;

                Ok(ThumbDataProcessingExecutionOutcome::RegisterWrite {
                    register_index,
                    value: result_value,
                })
            }
            Self::SubtractImmediate { register_index, immediate } => {
                let result_value = apply_thumb_subtract_immediate_effect(register_file, register_index, immediate)?;

                Ok(ThumbDataProcessingExecutionOutcome::RegisterWrite {
                    register_index,
                    value: result_value,
                })
            }
        }
    }
}

#[inline]
pub fn apply_thumb_compare_immediate_effect(
    register_file: &mut ArmRegisterFile,
    register_index: usize,
    immediate: u8,
) -> Result<(), DolrusError> {
    ensure_thumb_data_processing_execution_mode(register_file)?;
    let immediate_value = u32::from(immediate);
    let left_operand = register_file.read_register(register_index)?;
    let result_value = left_operand.wrapping_sub(immediate_value);

    let mut program_status_register = register_file.program_status_register();
    apply_arm_subtraction_flags(&mut program_status_register, left_operand, immediate_value, result_value);
    register_file.apply_cpsr(program_status_register)
}

#[inline]
pub fn apply_thumb_subtract_immediate_effect(
    register_file: &mut ArmRegisterFile,
    register_index: usize,
    immediate: u8,
) -> Result<u32, DolrusError> {
    ensure_thumb_data_processing_execution_mode(register_file)?;
    let immediate_value = u32::from(immediate);
    let left_operand = register_file.read_register(register_index)?;
    let result_value = left_operand.wrapping_sub(immediate_value);

    let mut program_status_register = register_file.program_status_register();
    apply_arm_subtraction_flags(&mut program_status_register, left_operand, immediate_value, result_value);
    register_file.apply_cpsr(program_status_register)?;
    register_file.write_register(register_index, result_value)?;
    Ok(result_value)
}

#[inline]
fn ensure_thumb_data_processing_execution_mode(register_file: &ArmRegisterFile) -> Result<(), DolrusError> {
    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Thumb {
        return Err(DolrusError::new("thumb data-processing opcode execution requires Thumb state"));
    }
    Ok(())
}

fn resolve_add_subtract_second_operand(
    register_file: &ArmRegisterFile,
    second_operand: ThumbAddSubtractSecondOperand,
) -> Result<u32, DolrusError> {
    match second_operand {
        ThumbAddSubtractSecondOperand::Register(register_index) => register_file.read_register(register_index),
        ThumbAddSubtractSecondOperand::Immediate(immediate) => Ok(u32::from(immediate)),
    }
}
