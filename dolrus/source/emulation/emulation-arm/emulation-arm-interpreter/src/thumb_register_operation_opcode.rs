#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ThumbRegisterOperationOpcode {
    Alu {
        destination_register_index: usize,
        source_register_index: usize,
        operation: ThumbRegisterAluOperation,
    },
    HighRegister {
        destination_register_index: usize,
        source_register_index: usize,
        operation: ThumbHighRegisterOperation,
    },
    BranchExchange {
        register_index: usize,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ThumbRegisterAluOperation {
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
pub(crate) enum ThumbHighRegisterOperation {
    Add,
    Compare,
    Move,
}

const THUMB_REGISTER_ALU_CLASS_MASK: u16 = 0xFC00;
const THUMB_REGISTER_ALU_CLASS_BITS: u16 = 0x4000;
const THUMB_HIGH_REGISTER_CLASS_MASK: u16 = 0xFC00;
const THUMB_HIGH_REGISTER_CLASS_BITS: u16 = 0x4400;
const THUMB_REGISTER_ALU_OPERATION_MASK: u16 = 0x03C0;
const THUMB_HIGH_REGISTER_OPERATION_MASK: u16 = 0x0300;
const THUMB_HIGH_REGISTER_DESTINATION_BIT: u16 = 1 << 7;
const THUMB_HIGH_REGISTER_SOURCE_BIT: u16 = 1 << 6;

pub(crate) fn decode_thumb_register_operation_opcode(opcode: u16) -> Option<ThumbRegisterOperationOpcode> {
    if opcode & THUMB_REGISTER_ALU_CLASS_MASK == THUMB_REGISTER_ALU_CLASS_BITS {
        return decode_thumb_register_alu_opcode(opcode);
    }

    if opcode & THUMB_HIGH_REGISTER_CLASS_MASK == THUMB_HIGH_REGISTER_CLASS_BITS {
        return decode_thumb_high_register_opcode(opcode);
    }

    None
}

fn decode_thumb_register_alu_opcode(opcode: u16) -> Option<ThumbRegisterOperationOpcode> {
    let operation = match ((opcode & THUMB_REGISTER_ALU_OPERATION_MASK) >> 6) as u8 {
        0 => ThumbRegisterAluOperation::And,
        1 => ThumbRegisterAluOperation::ExclusiveOr,
        2 => ThumbRegisterAluOperation::LogicalShiftLeft,
        3 => ThumbRegisterAluOperation::LogicalShiftRight,
        4 => ThumbRegisterAluOperation::ArithmeticShiftRight,
        5 => ThumbRegisterAluOperation::AddWithCarry,
        6 => ThumbRegisterAluOperation::SubtractWithCarry,
        7 => ThumbRegisterAluOperation::RotateRight,
        8 => ThumbRegisterAluOperation::Test,
        9 => ThumbRegisterAluOperation::Negate,
        10 => ThumbRegisterAluOperation::Compare,
        11 => ThumbRegisterAluOperation::CompareNegative,
        12 => ThumbRegisterAluOperation::Or,
        13 => ThumbRegisterAluOperation::Multiply,
        14 => ThumbRegisterAluOperation::BitClear,
        15 => ThumbRegisterAluOperation::MoveNot,
        _ => return None,
    };

    Some(ThumbRegisterOperationOpcode::Alu {
        destination_register_index: usize::from(opcode & 0x0007),
        source_register_index: usize::from((opcode >> 3) & 0x0007),
        operation,
    })
}

fn decode_thumb_high_register_opcode(opcode: u16) -> Option<ThumbRegisterOperationOpcode> {
    let destination_register_index = usize::from(opcode & 0x0007) | if opcode & THUMB_HIGH_REGISTER_DESTINATION_BIT == 0 { 0 } else { 8 };
    let source_register_index = usize::from((opcode >> 3) & 0x0007) | if opcode & THUMB_HIGH_REGISTER_SOURCE_BIT == 0 { 0 } else { 8 };

    match ((opcode & THUMB_HIGH_REGISTER_OPERATION_MASK) >> 8) as u8 {
        0 => Some(ThumbRegisterOperationOpcode::HighRegister {
            destination_register_index,
            source_register_index,
            operation: ThumbHighRegisterOperation::Add,
        }),
        1 => Some(ThumbRegisterOperationOpcode::HighRegister {
            destination_register_index,
            source_register_index,
            operation: ThumbHighRegisterOperation::Compare,
        }),
        2 => Some(ThumbRegisterOperationOpcode::HighRegister {
            destination_register_index,
            source_register_index,
            operation: ThumbHighRegisterOperation::Move,
        }),
        3 => {
            if opcode & THUMB_HIGH_REGISTER_DESTINATION_BIT != 0 {
                return None;
            }

            Some(ThumbRegisterOperationOpcode::BranchExchange {
                register_index: usize::from((opcode >> 3) & 0x000F),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{ThumbHighRegisterOperation, ThumbRegisterAluOperation, ThumbRegisterOperationOpcode, decode_thumb_register_operation_opcode};

    #[test]
    fn decodes_thumb_register_alu_opcodes() {
        assert_eq!(
            decode_thumb_register_operation_opcode(0x4011),
            Some(ThumbRegisterOperationOpcode::Alu {
                destination_register_index: 1,
                source_register_index: 2,
                operation: ThumbRegisterAluOperation::And,
            })
        );
        assert_eq!(
            decode_thumb_register_operation_opcode(0x41DC),
            Some(ThumbRegisterOperationOpcode::Alu {
                destination_register_index: 4,
                source_register_index: 3,
                operation: ThumbRegisterAluOperation::RotateRight,
            })
        );
        assert_eq!(
            decode_thumb_register_operation_opcode(0x4351),
            Some(ThumbRegisterOperationOpcode::Alu {
                destination_register_index: 1,
                source_register_index: 2,
                operation: ThumbRegisterAluOperation::Multiply,
            })
        );
    }

    #[test]
    fn decodes_high_register_operations_and_branch_exchange() {
        assert_eq!(
            decode_thumb_register_operation_opcode(0x4488),
            Some(ThumbRegisterOperationOpcode::HighRegister {
                destination_register_index: 8,
                source_register_index: 1,
                operation: ThumbHighRegisterOperation::Add,
            })
        );
        assert_eq!(
            decode_thumb_register_operation_opcode(0x45C8),
            Some(ThumbRegisterOperationOpcode::HighRegister {
                destination_register_index: 8,
                source_register_index: 9,
                operation: ThumbHighRegisterOperation::Compare,
            })
        );
        assert_eq!(
            decode_thumb_register_operation_opcode(0x46C7),
            Some(ThumbRegisterOperationOpcode::HighRegister {
                destination_register_index: 15,
                source_register_index: 8,
                operation: ThumbHighRegisterOperation::Move,
            })
        );
        assert_eq!(
            decode_thumb_register_operation_opcode(0x4740),
            Some(ThumbRegisterOperationOpcode::BranchExchange { register_index: 8 })
        );
    }

    #[test]
    fn ignores_non_matching_or_unsupported_register_operation_opcodes() {
        assert_eq!(decode_thumb_register_operation_opcode(0x4800), None);
        assert_eq!(decode_thumb_register_operation_opcode(0x4780), None);
    }
}
