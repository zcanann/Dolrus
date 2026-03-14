use crate::arm_shifted_register_operand::{ArmShiftAmount, ArmShiftType, ArmShiftedRegisterOperandSpec};

const THUMB_IMMEDIATE_DATA_PROCESSING_CLASS_MASK: u16 = 0xE000;
const THUMB_IMMEDIATE_DATA_PROCESSING_CLASS_BITS: u16 = 0x2000;
const THUMB_ADD_SUBTRACT_CLASS_MASK: u16 = 0xF800;
const THUMB_ADD_SUBTRACT_CLASS_BITS: u16 = 0x1800;
const THUMB_SHIFT_BY_IMMEDIATE_CLASS_MASK: u16 = 0xE000;
const THUMB_SHIFT_BY_IMMEDIATE_CLASS_BITS: u16 = 0x0000;
const THUMB_IMMEDIATE_OPERATION_MASK: u16 = 0x1800;
const THUMB_ADD_SUBTRACT_IMMEDIATE_BIT: u16 = 1 << 10;
const THUMB_ADD_SUBTRACT_SUBTRACT_BIT: u16 = 1 << 9;
const THUMB_SHIFT_OPERATION_MASK: u16 = 0x1800;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ThumbDataProcessingOpcode {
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
    Immediate {
        register_index: usize,
        immediate: u8,
        operation: ThumbImmediateDataProcessingOperation,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ThumbAddSubtractSecondOperand {
    Register(usize),
    Immediate(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ThumbImmediateDataProcessingOperation {
    Move,
    Compare,
    Add,
    Subtract,
}

pub(crate) fn decode_thumb_data_processing_opcode(opcode: u16) -> Option<ThumbDataProcessingOpcode> {
    if opcode & THUMB_IMMEDIATE_DATA_PROCESSING_CLASS_MASK == THUMB_IMMEDIATE_DATA_PROCESSING_CLASS_BITS {
        return decode_thumb_immediate_data_processing_opcode(opcode);
    }

    if opcode & THUMB_ADD_SUBTRACT_CLASS_MASK == THUMB_ADD_SUBTRACT_CLASS_BITS {
        return decode_thumb_add_subtract_opcode(opcode);
    }

    if opcode & THUMB_SHIFT_BY_IMMEDIATE_CLASS_MASK == THUMB_SHIFT_BY_IMMEDIATE_CLASS_BITS {
        return decode_thumb_shift_by_immediate_opcode(opcode);
    }

    None
}

fn decode_thumb_shift_by_immediate_opcode(opcode: u16) -> Option<ThumbDataProcessingOpcode> {
    let shift_type = match ((opcode & THUMB_SHIFT_OPERATION_MASK) >> 11) as u8 {
        0 => ArmShiftType::LogicalLeft,
        1 => ArmShiftType::LogicalRight,
        2 => ArmShiftType::ArithmeticRight,
        _ => return None,
    };

    Some(ThumbDataProcessingOpcode::ShiftByImmediate {
        destination_register_index: usize::from(opcode & 0x0007),
        shifted_operand_spec: ArmShiftedRegisterOperandSpec {
            source_register_index: usize::from((opcode >> 3) & 0x0007),
            shift_type,
            shift_amount: ArmShiftAmount::Immediate(((opcode >> 6) & 0x001F) as u8),
        },
    })
}

fn decode_thumb_add_subtract_opcode(opcode: u16) -> Option<ThumbDataProcessingOpcode> {
    let second_operand = if opcode & THUMB_ADD_SUBTRACT_IMMEDIATE_BIT == 0 {
        ThumbAddSubtractSecondOperand::Register(usize::from((opcode >> 6) & 0x0007))
    } else {
        ThumbAddSubtractSecondOperand::Immediate(((opcode >> 6) & 0x0007) as u8)
    };

    Some(ThumbDataProcessingOpcode::AddSubtract {
        source_register_index: usize::from((opcode >> 3) & 0x0007),
        destination_register_index: usize::from(opcode & 0x0007),
        second_operand,
        subtract: opcode & THUMB_ADD_SUBTRACT_SUBTRACT_BIT != 0,
    })
}

fn decode_thumb_immediate_data_processing_opcode(opcode: u16) -> Option<ThumbDataProcessingOpcode> {
    let operation = match ((opcode & THUMB_IMMEDIATE_OPERATION_MASK) >> 11) as u8 {
        0 => ThumbImmediateDataProcessingOperation::Move,
        1 => ThumbImmediateDataProcessingOperation::Compare,
        2 => ThumbImmediateDataProcessingOperation::Add,
        3 => ThumbImmediateDataProcessingOperation::Subtract,
        _ => return None,
    };

    Some(ThumbDataProcessingOpcode::Immediate {
        register_index: usize::from((opcode >> 8) & 0x0007),
        immediate: (opcode & 0x00FF) as u8,
        operation,
    })
}

#[cfg(test)]
mod tests {
    use crate::arm_shifted_register_operand::{ArmShiftAmount, ArmShiftType, ArmShiftedRegisterOperandSpec};

    use super::{ThumbAddSubtractSecondOperand, ThumbDataProcessingOpcode, ThumbImmediateDataProcessingOperation, decode_thumb_data_processing_opcode};

    #[test]
    fn decodes_shift_by_immediate_opcodes() {
        assert_eq!(
            decode_thumb_data_processing_opcode(0x00D1),
            Some(ThumbDataProcessingOpcode::ShiftByImmediate {
                destination_register_index: 1,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 2,
                    shift_type: ArmShiftType::LogicalLeft,
                    shift_amount: ArmShiftAmount::Immediate(3),
                },
            })
        );
        assert_eq!(
            decode_thumb_data_processing_opcode(0x0811),
            Some(ThumbDataProcessingOpcode::ShiftByImmediate {
                destination_register_index: 1,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 2,
                    shift_type: ArmShiftType::LogicalRight,
                    shift_amount: ArmShiftAmount::Immediate(0),
                },
            })
        );
        assert_eq!(
            decode_thumb_data_processing_opcode(0x1011),
            Some(ThumbDataProcessingOpcode::ShiftByImmediate {
                destination_register_index: 1,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 2,
                    shift_type: ArmShiftType::ArithmeticRight,
                    shift_amount: ArmShiftAmount::Immediate(0),
                },
            })
        );
    }

    #[test]
    fn decodes_add_subtract_register_and_immediate_opcodes() {
        assert_eq!(
            decode_thumb_data_processing_opcode(0x18D1),
            Some(ThumbDataProcessingOpcode::AddSubtract {
                source_register_index: 2,
                destination_register_index: 1,
                second_operand: ThumbAddSubtractSecondOperand::Register(3),
                subtract: false,
            })
        );
        assert_eq!(
            decode_thumb_data_processing_opcode(0x1F51),
            Some(ThumbDataProcessingOpcode::AddSubtract {
                source_register_index: 2,
                destination_register_index: 1,
                second_operand: ThumbAddSubtractSecondOperand::Immediate(5),
                subtract: true,
            })
        );
    }

    #[test]
    fn decodes_immediate_move_compare_add_and_subtract_opcodes() {
        assert_eq!(
            decode_thumb_data_processing_opcode(0x21AB),
            Some(ThumbDataProcessingOpcode::Immediate {
                register_index: 1,
                immediate: 0xAB,
                operation: ThumbImmediateDataProcessingOperation::Move,
            })
        );
        assert_eq!(
            decode_thumb_data_processing_opcode(0x2901),
            Some(ThumbDataProcessingOpcode::Immediate {
                register_index: 1,
                immediate: 1,
                operation: ThumbImmediateDataProcessingOperation::Compare,
            })
        );
        assert_eq!(
            decode_thumb_data_processing_opcode(0x3102),
            Some(ThumbDataProcessingOpcode::Immediate {
                register_index: 1,
                immediate: 2,
                operation: ThumbImmediateDataProcessingOperation::Add,
            })
        );
        assert_eq!(
            decode_thumb_data_processing_opcode(0x3902),
            Some(ThumbDataProcessingOpcode::Immediate {
                register_index: 1,
                immediate: 2,
                operation: ThumbImmediateDataProcessingOperation::Subtract,
            })
        );
    }

    #[test]
    fn ignores_non_matching_or_unsupported_thumb_opcodes() {
        assert_eq!(decode_thumb_data_processing_opcode(0x4001), None);
        assert_eq!(decode_thumb_data_processing_opcode(0x4800), None);
    }
}
