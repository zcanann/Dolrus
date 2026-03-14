use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmRegisterFile};

const ARM_SHIFTED_REGISTER_OPERAND_SHIFT_TYPE_MASK: u32 = 0x0000_0060;
const ARM_SHIFTED_REGISTER_OPERAND_SHIFT_IMMEDIATE_MASK: u32 = 0x0000_0F80;
const ARM_SHIFTED_REGISTER_OPERAND_SHIFT_REGISTER_MASK: u32 = 0x0000_0F00;
const ARM_SHIFTED_REGISTER_OPERAND_SOURCE_REGISTER_MASK: u32 = 0x0000_000F;
const ARM_SHIFTED_REGISTER_OPERAND_SHIFT_BY_REGISTER_BIT: u32 = 1 << 4;
const ARM_SHIFTED_REGISTER_OPERAND_REGISTER_SHIFT_RESERVED_BIT: u32 = 1 << 7;

const ARM_LOGICAL_LEFT_SHIFT_TYPE_BITS: u8 = 0;
const ARM_LOGICAL_RIGHT_SHIFT_TYPE_BITS: u8 = 1;
const ARM_ARITHMETIC_RIGHT_SHIFT_TYPE_BITS: u8 = 2;
const ARM_ROTATE_RIGHT_SHIFT_TYPE_BITS: u8 = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ArmShiftedRegisterOperand {
    pub value: u32,
    pub carry_out: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ArmShiftedRegisterOperandSpec {
    pub source_register_index: usize,
    pub shift_type: ArmShiftType,
    pub shift_amount: ArmShiftAmount,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArmShiftAmount {
    Immediate(u8),
    Register(usize),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArmShiftType {
    LogicalLeft,
    LogicalRight,
    ArithmeticRight,
    RotateRight,
}

pub(crate) fn decode_arm_shifted_register_operand_spec(opcode: u32) -> Option<ArmShiftedRegisterOperandSpec> {
    let source_register_index = (opcode & ARM_SHIFTED_REGISTER_OPERAND_SOURCE_REGISTER_MASK) as usize;
    let shift_type = decode_arm_shift_type(((opcode & ARM_SHIFTED_REGISTER_OPERAND_SHIFT_TYPE_MASK) >> 5) as u8)?;

    if opcode & ARM_SHIFTED_REGISTER_OPERAND_SHIFT_BY_REGISTER_BIT == 0 {
        let shift_amount = ((opcode & ARM_SHIFTED_REGISTER_OPERAND_SHIFT_IMMEDIATE_MASK) >> 7) as u8;
        return Some(ArmShiftedRegisterOperandSpec {
            source_register_index,
            shift_type,
            shift_amount: ArmShiftAmount::Immediate(shift_amount),
        });
    }

    if opcode & ARM_SHIFTED_REGISTER_OPERAND_REGISTER_SHIFT_RESERVED_BIT != 0 {
        return None;
    }

    let shift_register_index = ((opcode & ARM_SHIFTED_REGISTER_OPERAND_SHIFT_REGISTER_MASK) >> 8) as usize;
    Some(ArmShiftedRegisterOperandSpec {
        source_register_index,
        shift_type,
        shift_amount: ArmShiftAmount::Register(shift_register_index),
    })
}

pub(crate) fn evaluate_arm_shifted_register_operand(
    register_file: &ArmRegisterFile,
    operand_spec: ArmShiftedRegisterOperandSpec,
) -> Result<ArmShiftedRegisterOperand, DolrusError> {
    let carry_in = register_file.program_status_register().carry();
    let source_register_value = register_file.read_register(operand_spec.source_register_index)?;

    Ok(match operand_spec.shift_amount {
        ArmShiftAmount::Immediate(shift_amount) => {
            evaluate_immediate_shifted_register_operand(source_register_value, operand_spec.shift_type, shift_amount, carry_in)
        }
        ArmShiftAmount::Register(shift_register_index) => {
            let shift_amount = (register_file.read_register(shift_register_index)? & 0xFF) as u8;
            let shift_value = if operand_spec.source_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
                source_register_value.wrapping_add(4)
            } else {
                source_register_value
            };

            evaluate_register_shifted_register_operand(shift_value, operand_spec.shift_type, shift_amount, carry_in)
        }
    })
}

fn decode_arm_shift_type(shift_type_bits: u8) -> Option<ArmShiftType> {
    match shift_type_bits {
        ARM_LOGICAL_LEFT_SHIFT_TYPE_BITS => Some(ArmShiftType::LogicalLeft),
        ARM_LOGICAL_RIGHT_SHIFT_TYPE_BITS => Some(ArmShiftType::LogicalRight),
        ARM_ARITHMETIC_RIGHT_SHIFT_TYPE_BITS => Some(ArmShiftType::ArithmeticRight),
        ARM_ROTATE_RIGHT_SHIFT_TYPE_BITS => Some(ArmShiftType::RotateRight),
        _ => None,
    }
}

fn evaluate_immediate_shifted_register_operand(
    source_register_value: u32,
    shift_type: ArmShiftType,
    shift_amount: u8,
    carry_in: bool,
) -> ArmShiftedRegisterOperand {
    match shift_type {
        ArmShiftType::LogicalLeft => evaluate_logical_left_immediate_shift(source_register_value, shift_amount, carry_in),
        ArmShiftType::LogicalRight => evaluate_logical_right_immediate_shift(source_register_value, shift_amount),
        ArmShiftType::ArithmeticRight => evaluate_arithmetic_right_immediate_shift(source_register_value, shift_amount),
        ArmShiftType::RotateRight => evaluate_rotate_right_immediate_shift(source_register_value, shift_amount, carry_in),
    }
}

fn evaluate_register_shifted_register_operand(
    source_register_value: u32,
    shift_type: ArmShiftType,
    shift_amount: u8,
    carry_in: bool,
) -> ArmShiftedRegisterOperand {
    match shift_type {
        ArmShiftType::LogicalLeft => evaluate_logical_left_register_shift(source_register_value, shift_amount, carry_in),
        ArmShiftType::LogicalRight => evaluate_logical_right_register_shift(source_register_value, shift_amount, carry_in),
        ArmShiftType::ArithmeticRight => evaluate_arithmetic_right_register_shift(source_register_value, shift_amount, carry_in),
        ArmShiftType::RotateRight => evaluate_rotate_right_register_shift(source_register_value, shift_amount, carry_in),
    }
}

fn evaluate_logical_left_immediate_shift(
    source_register_value: u32,
    shift_amount: u8,
    carry_in: bool,
) -> ArmShiftedRegisterOperand {
    if shift_amount == 0 {
        return ArmShiftedRegisterOperand {
            value: source_register_value,
            carry_out: carry_in,
        };
    }

    ArmShiftedRegisterOperand {
        value: source_register_value << u32::from(shift_amount),
        carry_out: (source_register_value >> u32::from(32 - shift_amount)) & 1 != 0,
    }
}

fn evaluate_logical_right_immediate_shift(
    source_register_value: u32,
    shift_amount: u8,
) -> ArmShiftedRegisterOperand {
    if shift_amount == 0 {
        return ArmShiftedRegisterOperand {
            value: 0,
            carry_out: source_register_value & 0x8000_0000 != 0,
        };
    }

    ArmShiftedRegisterOperand {
        value: source_register_value >> u32::from(shift_amount),
        carry_out: (source_register_value >> u32::from(shift_amount - 1)) & 1 != 0,
    }
}

fn evaluate_arithmetic_right_immediate_shift(
    source_register_value: u32,
    shift_amount: u8,
) -> ArmShiftedRegisterOperand {
    if shift_amount == 0 {
        let carry_out = source_register_value & 0x8000_0000 != 0;
        return ArmShiftedRegisterOperand {
            value: sign_fill_from_source(source_register_value),
            carry_out,
        };
    }

    ArmShiftedRegisterOperand {
        value: ((source_register_value as i32) >> u32::from(shift_amount)) as u32,
        carry_out: (source_register_value >> u32::from(shift_amount - 1)) & 1 != 0,
    }
}

fn evaluate_rotate_right_immediate_shift(
    source_register_value: u32,
    shift_amount: u8,
    carry_in: bool,
) -> ArmShiftedRegisterOperand {
    if shift_amount == 0 {
        return ArmShiftedRegisterOperand {
            value: (u32::from(carry_in) << 31) | (source_register_value >> 1),
            carry_out: source_register_value & 1 != 0,
        };
    }

    ArmShiftedRegisterOperand {
        value: source_register_value.rotate_right(u32::from(shift_amount)),
        carry_out: (source_register_value >> u32::from(shift_amount - 1)) & 1 != 0,
    }
}

fn evaluate_logical_left_register_shift(
    source_register_value: u32,
    shift_amount: u8,
    carry_in: bool,
) -> ArmShiftedRegisterOperand {
    if shift_amount == 0 {
        return ArmShiftedRegisterOperand {
            value: source_register_value,
            carry_out: carry_in,
        };
    }

    if shift_amount < 32 {
        return ArmShiftedRegisterOperand {
            value: source_register_value << u32::from(shift_amount),
            carry_out: (source_register_value >> u32::from(32 - shift_amount)) & 1 != 0,
        };
    }

    if shift_amount == 32 {
        return ArmShiftedRegisterOperand {
            value: 0,
            carry_out: source_register_value & 1 != 0,
        };
    }

    ArmShiftedRegisterOperand { value: 0, carry_out: false }
}

fn evaluate_logical_right_register_shift(
    source_register_value: u32,
    shift_amount: u8,
    carry_in: bool,
) -> ArmShiftedRegisterOperand {
    if shift_amount == 0 {
        return ArmShiftedRegisterOperand {
            value: source_register_value,
            carry_out: carry_in,
        };
    }

    if shift_amount < 32 {
        return ArmShiftedRegisterOperand {
            value: source_register_value >> u32::from(shift_amount),
            carry_out: (source_register_value >> u32::from(shift_amount - 1)) & 1 != 0,
        };
    }

    if shift_amount == 32 {
        return ArmShiftedRegisterOperand {
            value: 0,
            carry_out: source_register_value & 0x8000_0000 != 0,
        };
    }

    ArmShiftedRegisterOperand { value: 0, carry_out: false }
}

fn evaluate_arithmetic_right_register_shift(
    source_register_value: u32,
    shift_amount: u8,
    carry_in: bool,
) -> ArmShiftedRegisterOperand {
    if shift_amount == 0 {
        return ArmShiftedRegisterOperand {
            value: source_register_value,
            carry_out: carry_in,
        };
    }

    if shift_amount < 32 {
        return ArmShiftedRegisterOperand {
            value: ((source_register_value as i32) >> u32::from(shift_amount)) as u32,
            carry_out: (source_register_value >> u32::from(shift_amount - 1)) & 1 != 0,
        };
    }

    let carry_out = source_register_value & 0x8000_0000 != 0;
    ArmShiftedRegisterOperand {
        value: sign_fill_from_source(source_register_value),
        carry_out,
    }
}

fn evaluate_rotate_right_register_shift(
    source_register_value: u32,
    shift_amount: u8,
    carry_in: bool,
) -> ArmShiftedRegisterOperand {
    if shift_amount == 0 {
        return ArmShiftedRegisterOperand {
            value: source_register_value,
            carry_out: carry_in,
        };
    }

    let rotate_amount = shift_amount & 0x1F;
    if rotate_amount == 0 {
        return ArmShiftedRegisterOperand {
            value: source_register_value,
            carry_out: source_register_value & 0x8000_0000 != 0,
        };
    }

    ArmShiftedRegisterOperand {
        value: source_register_value.rotate_right(u32::from(rotate_amount)),
        carry_out: (source_register_value >> u32::from(rotate_amount - 1)) & 1 != 0,
    }
}

fn sign_fill_from_source(source_register_value: u32) -> u32 {
    if source_register_value & 0x8000_0000 != 0 { u32::MAX } else { 0 }
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmRegisterFile};

    use super::{
        ArmShiftAmount, ArmShiftType, ArmShiftedRegisterOperand, ArmShiftedRegisterOperandSpec, decode_arm_shifted_register_operand_spec,
        evaluate_arm_shifted_register_operand,
    };

    #[test]
    fn decodes_immediate_and_register_shift_operand_specs() {
        assert_eq!(
            decode_arm_shifted_register_operand_spec(0xE092_1083),
            Some(ArmShiftedRegisterOperandSpec {
                source_register_index: 3,
                shift_type: ArmShiftType::LogicalLeft,
                shift_amount: ArmShiftAmount::Immediate(1),
            })
        );
        assert_eq!(
            decode_arm_shifted_register_operand_spec(0xE1B0_121F),
            Some(ArmShiftedRegisterOperandSpec {
                source_register_index: 15,
                shift_type: ArmShiftType::LogicalLeft,
                shift_amount: ArmShiftAmount::Register(2),
            })
        );
    }

    #[test]
    fn rejects_register_shift_encodings_that_set_the_reserved_bit() {
        assert_eq!(decode_arm_shifted_register_operand_spec(0x0000_0090), None);
    }

    #[test]
    fn preserves_the_input_value_and_carry_for_logical_left_shift_zero() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(2, 0x1234_5678).unwrap();

        let operand = evaluate_arm_shifted_register_operand(
            &register_file,
            ArmShiftedRegisterOperandSpec {
                source_register_index: 2,
                shift_type: ArmShiftType::LogicalLeft,
                shift_amount: ArmShiftAmount::Immediate(0),
            },
        )
        .unwrap();

        assert_eq!(
            operand,
            ArmShiftedRegisterOperand {
                value: 0x1234_5678,
                carry_out: true,
            }
        );
    }

    #[test]
    fn treats_rotate_right_immediate_zero_as_rrx() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_carry(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file.write_register(2, 1).unwrap();

        let operand = evaluate_arm_shifted_register_operand(
            &register_file,
            ArmShiftedRegisterOperandSpec {
                source_register_index: 2,
                shift_type: ArmShiftType::RotateRight,
                shift_amount: ArmShiftAmount::Immediate(0),
            },
        )
        .unwrap();

        assert_eq!(
            operand,
            ArmShiftedRegisterOperand {
                value: 0x8000_0000,
                carry_out: true,
            }
        );
    }

    #[test]
    fn treats_arithmetic_right_immediate_zero_as_a_sign_fill() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(4, 0x8000_0000).unwrap();

        let operand = evaluate_arm_shifted_register_operand(
            &register_file,
            ArmShiftedRegisterOperandSpec {
                source_register_index: 4,
                shift_type: ArmShiftType::ArithmeticRight,
                shift_amount: ArmShiftAmount::Immediate(0),
            },
        )
        .unwrap();

        assert_eq!(
            operand,
            ArmShiftedRegisterOperand {
                value: u32::MAX,
                carry_out: true,
            }
        );
    }

    #[test]
    fn adds_the_extra_program_counter_bias_for_register_shift_operands() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();
        register_file.write_register(2, 1).unwrap();

        let operand = evaluate_arm_shifted_register_operand(
            &register_file,
            ArmShiftedRegisterOperandSpec {
                source_register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                shift_type: ArmShiftType::LogicalLeft,
                shift_amount: ArmShiftAmount::Register(2),
            },
        )
        .unwrap();

        assert_eq!(
            operand,
            ArmShiftedRegisterOperand {
                value: 0x1000_0018,
                carry_out: false,
            }
        );
    }

    #[test]
    fn keeps_rotate_right_register_values_when_the_shift_is_a_multiple_of_thirty_two() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(1, 0x8000_0001).unwrap();
        register_file.write_register(2, 32).unwrap();

        let operand = evaluate_arm_shifted_register_operand(
            &register_file,
            ArmShiftedRegisterOperandSpec {
                source_register_index: 1,
                shift_type: ArmShiftType::RotateRight,
                shift_amount: ArmShiftAmount::Register(2),
            },
        )
        .unwrap();

        assert_eq!(
            operand,
            ArmShiftedRegisterOperand {
                value: 0x8000_0001,
                carry_out: true,
            }
        );
    }
}
