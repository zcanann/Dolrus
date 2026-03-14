use crate::arm_shifted_register_operand::{ArmShiftedRegisterOperandSpec, decode_arm_shifted_register_operand_spec};

const ARM_DATA_PROCESSING_REGISTER_CLASS_MASK: u32 = 0x0E00_0000;
const ARM_DATA_PROCESSING_REGISTER_CLASS_BITS: u32 = 0x0000_0000;
const ARM_DATA_PROCESSING_OPERATION_CODE_MASK: u32 = 0x01E0_0000;
const ARM_DATA_PROCESSING_SET_FLAGS_BIT: u32 = 1 << 20;
const ARM_DATA_PROCESSING_SOURCE_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_DATA_PROCESSING_DESTINATION_REGISTER_MASK: u32 = 0x0000_F000;

const ARM_DATA_PROCESSING_AND_OPERATION_CODE: u8 = 0x0;
const ARM_DATA_PROCESSING_EXCLUSIVE_OR_OPERATION_CODE: u8 = 0x1;
const ARM_DATA_PROCESSING_SUBTRACT_OPERATION_CODE: u8 = 0x2;
const ARM_DATA_PROCESSING_REVERSE_SUBTRACT_OPERATION_CODE: u8 = 0x3;
const ARM_DATA_PROCESSING_ADD_OPERATION_CODE: u8 = 0x4;
const ARM_DATA_PROCESSING_ADD_WITH_CARRY_OPERATION_CODE: u8 = 0x5;
const ARM_DATA_PROCESSING_SUBTRACT_WITH_CARRY_OPERATION_CODE: u8 = 0x6;
const ARM_DATA_PROCESSING_REVERSE_SUBTRACT_WITH_CARRY_OPERATION_CODE: u8 = 0x7;
const ARM_DATA_PROCESSING_TEST_OPERATION_CODE: u8 = 0x8;
const ARM_DATA_PROCESSING_TEST_EQUIVALENCE_OPERATION_CODE: u8 = 0x9;
const ARM_DATA_PROCESSING_COMPARE_OPERATION_CODE: u8 = 0xA;
const ARM_DATA_PROCESSING_COMPARE_NEGATIVE_OPERATION_CODE: u8 = 0xB;
const ARM_DATA_PROCESSING_INCLUSIVE_OR_OPERATION_CODE: u8 = 0xC;
const ARM_DATA_PROCESSING_MOVE_OPERATION_CODE: u8 = 0xD;
const ARM_DATA_PROCESSING_BIT_CLEAR_OPERATION_CODE: u8 = 0xE;
const ARM_DATA_PROCESSING_MOVE_NOT_OPERATION_CODE: u8 = 0xF;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArmDataProcessingRegisterOpcode {
    And {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    ExclusiveOr {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    Add {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    Subtract {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    ReverseSubtract {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    AddWithCarry {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    SubtractWithCarry {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    ReverseSubtractWithCarry {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    Compare {
        source_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    Test {
        source_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    TestEquivalence {
        source_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    CompareNegative {
        source_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    InclusiveOr {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    Move {
        set_condition_flags: bool,
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    BitClear {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    MoveNot {
        set_condition_flags: bool,
        destination_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
}

pub(crate) fn decode_arm_data_processing_register_opcode(opcode: u32) -> Option<ArmDataProcessingRegisterOpcode> {
    if opcode & ARM_DATA_PROCESSING_REGISTER_CLASS_MASK != ARM_DATA_PROCESSING_REGISTER_CLASS_BITS {
        return None;
    }

    let shifted_operand_spec = decode_arm_shifted_register_operand_spec(opcode)?;
    let set_condition_flags = opcode & ARM_DATA_PROCESSING_SET_FLAGS_BIT != 0;
    let source_register_index = ((opcode & ARM_DATA_PROCESSING_SOURCE_REGISTER_MASK) >> 16) as usize;
    let destination_register_index = ((opcode & ARM_DATA_PROCESSING_DESTINATION_REGISTER_MASK) >> 12) as usize;

    match ((opcode & ARM_DATA_PROCESSING_OPERATION_CODE_MASK) >> 21) as u8 {
        ARM_DATA_PROCESSING_AND_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::And {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_EXCLUSIVE_OR_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::ExclusiveOr {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_ADD_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::Add {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_SUBTRACT_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::Subtract {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_REVERSE_SUBTRACT_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::ReverseSubtract {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_ADD_WITH_CARRY_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::AddWithCarry {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_SUBTRACT_WITH_CARRY_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::SubtractWithCarry {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_REVERSE_SUBTRACT_WITH_CARRY_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::ReverseSubtractWithCarry {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_COMPARE_OPERATION_CODE if set_condition_flags => Some(ArmDataProcessingRegisterOpcode::Compare {
            source_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_TEST_OPERATION_CODE if set_condition_flags => Some(ArmDataProcessingRegisterOpcode::Test {
            source_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_TEST_EQUIVALENCE_OPERATION_CODE if set_condition_flags => Some(ArmDataProcessingRegisterOpcode::TestEquivalence {
            source_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_COMPARE_NEGATIVE_OPERATION_CODE if set_condition_flags => Some(ArmDataProcessingRegisterOpcode::CompareNegative {
            source_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_INCLUSIVE_OR_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::InclusiveOr {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_MOVE_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::Move {
            set_condition_flags,
            destination_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_BIT_CLEAR_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::BitClear {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_MOVE_NOT_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::MoveNot {
            set_condition_flags,
            destination_register_index,
            shifted_operand_spec,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::arm_shifted_register_operand::{ArmShiftAmount, ArmShiftType, ArmShiftedRegisterOperandSpec};

    use super::{ArmDataProcessingRegisterOpcode, decode_arm_data_processing_register_opcode};

    #[test]
    fn decodes_supported_register_data_processing_opcodes() {
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE012_1083),
            Some(ArmDataProcessingRegisterOpcode::And {
                set_condition_flags: true,
                source_register_index: 2,
                destination_register_index: 1,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 3,
                    shift_type: ArmShiftType::LogicalLeft,
                    shift_amount: ArmShiftAmount::Immediate(1),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE025_40A6),
            Some(ArmDataProcessingRegisterOpcode::ExclusiveOr {
                set_condition_flags: false,
                source_register_index: 5,
                destination_register_index: 4,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 6,
                    shift_type: ArmShiftType::LogicalRight,
                    shift_amount: ArmShiftAmount::Immediate(1),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE092_1083),
            Some(ArmDataProcessingRegisterOpcode::Add {
                set_condition_flags: true,
                source_register_index: 2,
                destination_register_index: 1,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 3,
                    shift_type: ArmShiftType::LogicalLeft,
                    shift_amount: ArmShiftAmount::Immediate(1),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE055_40A6),
            Some(ArmDataProcessingRegisterOpcode::Subtract {
                set_condition_flags: true,
                source_register_index: 5,
                destination_register_index: 4,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 6,
                    shift_type: ArmShiftType::LogicalRight,
                    shift_amount: ArmShiftAmount::Immediate(1),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE062_1083),
            Some(ArmDataProcessingRegisterOpcode::ReverseSubtract {
                set_condition_flags: false,
                source_register_index: 2,
                destination_register_index: 1,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 3,
                    shift_type: ArmShiftType::LogicalLeft,
                    shift_amount: ArmShiftAmount::Immediate(1),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE0B2_1083),
            Some(ArmDataProcessingRegisterOpcode::AddWithCarry {
                set_condition_flags: true,
                source_register_index: 2,
                destination_register_index: 1,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 3,
                    shift_type: ArmShiftType::LogicalLeft,
                    shift_amount: ArmShiftAmount::Immediate(1),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE0C5_40A6),
            Some(ArmDataProcessingRegisterOpcode::SubtractWithCarry {
                set_condition_flags: false,
                source_register_index: 5,
                destination_register_index: 4,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 6,
                    shift_type: ArmShiftType::LogicalRight,
                    shift_amount: ArmShiftAmount::Immediate(1),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE0F5_40A6),
            Some(ArmDataProcessingRegisterOpcode::ReverseSubtractWithCarry {
                set_condition_flags: true,
                source_register_index: 5,
                destination_register_index: 4,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 6,
                    shift_type: ArmShiftType::LogicalRight,
                    shift_amount: ArmShiftAmount::Immediate(1),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE153_0FC4),
            Some(ArmDataProcessingRegisterOpcode::Compare {
                source_register_index: 3,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 4,
                    shift_type: ArmShiftType::ArithmeticRight,
                    shift_amount: ArmShiftAmount::Immediate(31),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE113_0004),
            Some(ArmDataProcessingRegisterOpcode::Test {
                source_register_index: 3,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 4,
                    shift_type: ArmShiftType::LogicalLeft,
                    shift_amount: ArmShiftAmount::Immediate(0),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE133_0FC4),
            Some(ArmDataProcessingRegisterOpcode::TestEquivalence {
                source_register_index: 3,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 4,
                    shift_type: ArmShiftType::ArithmeticRight,
                    shift_amount: ArmShiftAmount::Immediate(31),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE173_0FC4),
            Some(ArmDataProcessingRegisterOpcode::CompareNegative {
                source_register_index: 3,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 4,
                    shift_type: ArmShiftType::ArithmeticRight,
                    shift_amount: ArmShiftAmount::Immediate(31),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE192_1083),
            Some(ArmDataProcessingRegisterOpcode::InclusiveOr {
                set_condition_flags: true,
                source_register_index: 2,
                destination_register_index: 1,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 3,
                    shift_type: ArmShiftType::LogicalLeft,
                    shift_amount: ArmShiftAmount::Immediate(1),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE1B0_121F),
            Some(ArmDataProcessingRegisterOpcode::Move {
                set_condition_flags: true,
                destination_register_index: 1,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 15,
                    shift_type: ArmShiftType::LogicalLeft,
                    shift_amount: ArmShiftAmount::Register(2),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE1C5_40A6),
            Some(ArmDataProcessingRegisterOpcode::BitClear {
                set_condition_flags: false,
                source_register_index: 5,
                destination_register_index: 4,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 6,
                    shift_type: ArmShiftType::LogicalRight,
                    shift_amount: ArmShiftAmount::Immediate(1),
                },
            })
        );
        assert_eq!(
            decode_arm_data_processing_register_opcode(0xE1F0_1062),
            Some(ArmDataProcessingRegisterOpcode::MoveNot {
                set_condition_flags: true,
                destination_register_index: 1,
                shifted_operand_spec: ArmShiftedRegisterOperandSpec {
                    source_register_index: 2,
                    shift_type: ArmShiftType::RotateRight,
                    shift_amount: ArmShiftAmount::Immediate(0),
                },
            })
        );
    }

    #[test]
    fn ignores_non_register_or_unsupported_data_processing_opcodes() {
        assert_eq!(decode_arm_data_processing_register_opcode(0xE292_1001), None);
        assert_eq!(decode_arm_data_processing_register_opcode(0xE121_1002), None);
        assert_eq!(decode_arm_data_processing_register_opcode(0xEA00_0001), None);
        assert_eq!(decode_arm_data_processing_register_opcode(0xE1A0_1092), None);
        assert_eq!(decode_arm_data_processing_register_opcode(0xE161_1002), None);
    }
}
