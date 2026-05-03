use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

use crate::thumb_address_operation_execution_outcome::ThumbAddressOperationExecutionOutcome;
use crate::thumb_address_operation_opcode::{ThumbAddressOperationOpcode, decode_thumb_address_operation_opcode};

const THUMB_PROGRAM_COUNTER_RELATIVE_BASE_MASK: u32 = 0xFFFF_FFFC;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThumbAddressOperationEffect {
    AddToRegister {
        destination_register_index: usize,
        base_register_index: usize,
        immediate_offset: u32,
    },
    AdjustStackPointer {
        subtract: bool,
        immediate_offset: u32,
    },
}

impl ThumbAddressOperationEffect {
    pub fn from_opcode_bits(opcode: u16) -> Option<Self> {
        match decode_thumb_address_operation_opcode(opcode)? {
            ThumbAddressOperationOpcode::AddToRegister {
                destination_register_index,
                base_register_index,
                immediate_offset,
            } => Some(Self::AddToRegister {
                destination_register_index,
                base_register_index,
                immediate_offset,
            }),
            ThumbAddressOperationOpcode::AdjustStackPointer { subtract, immediate_offset } => Some(Self::AdjustStackPointer { subtract, immediate_offset }),
        }
    }

    pub fn apply(
        self,
        register_file: &mut ArmRegisterFile,
    ) -> Result<ThumbAddressOperationExecutionOutcome, DolrusError> {
        if register_file.program_status_register().execution_mode() != ArmExecutionMode::Thumb {
            return Err(DolrusError::new("thumb address-operation opcode execution requires Thumb state"));
        }

        match self {
            Self::AddToRegister {
                destination_register_index,
                base_register_index,
                immediate_offset,
            } => {
                let base_value = register_file.read_register(base_register_index)?;
                let resolved_base_value = if base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
                    base_value & THUMB_PROGRAM_COUNTER_RELATIVE_BASE_MASK
                } else {
                    base_value
                };
                write_thumb_address_result(register_file, destination_register_index, resolved_base_value.wrapping_add(immediate_offset))
            }
            Self::AdjustStackPointer { subtract, immediate_offset } => {
                let stack_pointer_value = register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?;
                let result_value = if subtract {
                    stack_pointer_value.wrapping_sub(immediate_offset)
                } else {
                    stack_pointer_value.wrapping_add(immediate_offset)
                };

                write_thumb_address_result(register_file, ARM_STACK_POINTER_REGISTER_INDEX, result_value)
            }
        }
    }
}

fn write_thumb_address_result(
    register_file: &mut ArmRegisterFile,
    register_index: usize,
    value: u32,
) -> Result<ThumbAddressOperationExecutionOutcome, DolrusError> {
    register_file.write_register(register_index, value)?;
    Ok(ThumbAddressOperationExecutionOutcome::RegisterWrite { register_index, value })
}
