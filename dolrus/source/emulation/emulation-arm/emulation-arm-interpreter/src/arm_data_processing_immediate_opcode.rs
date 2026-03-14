const ARM_DATA_PROCESSING_IMMEDIATE_CLASS_MASK: u32 = 0x0E00_0000;
const ARM_DATA_PROCESSING_IMMEDIATE_CLASS_BITS: u32 = 0x0200_0000;
const ARM_DATA_PROCESSING_OPERATION_CODE_MASK: u32 = 0x01E0_0000;
const ARM_DATA_PROCESSING_SET_FLAGS_BIT: u32 = 1 << 20;
const ARM_DATA_PROCESSING_SOURCE_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_DATA_PROCESSING_DESTINATION_REGISTER_MASK: u32 = 0x0000_F000;
const ARM_DATA_PROCESSING_ROTATE_RIGHT_MASK: u32 = 0x0000_0F00;
const ARM_DATA_PROCESSING_IMMEDIATE_MASK: u32 = 0x0000_00FF;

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
pub(crate) enum ArmDataProcessingImmediateOpcode {
    And {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    ExclusiveOr {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    Add {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    Subtract {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    ReverseSubtract {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    AddWithCarry {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    SubtractWithCarry {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    ReverseSubtractWithCarry {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    Compare {
        source_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    Test {
        source_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    TestEquivalence {
        source_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    CompareNegative {
        source_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    InclusiveOr {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    Move {
        set_condition_flags: bool,
        destination_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    BitClear {
        set_condition_flags: bool,
        source_register_index: usize,
        destination_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    MoveNot {
        set_condition_flags: bool,
        destination_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
}

pub(crate) fn decode_arm_data_processing_immediate_opcode(opcode: u32) -> Option<ArmDataProcessingImmediateOpcode> {
    if opcode & ARM_DATA_PROCESSING_IMMEDIATE_CLASS_MASK != ARM_DATA_PROCESSING_IMMEDIATE_CLASS_BITS {
        return None;
    }

    let set_condition_flags = opcode & ARM_DATA_PROCESSING_SET_FLAGS_BIT != 0;
    let source_register_index = ((opcode & ARM_DATA_PROCESSING_SOURCE_REGISTER_MASK) >> 16) as usize;
    let destination_register_index = ((opcode & ARM_DATA_PROCESSING_DESTINATION_REGISTER_MASK) >> 12) as usize;
    let rotate_right_bits = (((opcode & ARM_DATA_PROCESSING_ROTATE_RIGHT_MASK) >> 8) as u8).wrapping_mul(2);
    let immediate_value = (opcode & ARM_DATA_PROCESSING_IMMEDIATE_MASK) as u8;

    match ((opcode & ARM_DATA_PROCESSING_OPERATION_CODE_MASK) >> 21) as u8 {
        ARM_DATA_PROCESSING_AND_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::And {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_EXCLUSIVE_OR_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::ExclusiveOr {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_ADD_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::Add {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_SUBTRACT_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::Subtract {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_REVERSE_SUBTRACT_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::ReverseSubtract {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_ADD_WITH_CARRY_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::AddWithCarry {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_SUBTRACT_WITH_CARRY_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::SubtractWithCarry {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_REVERSE_SUBTRACT_WITH_CARRY_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::ReverseSubtractWithCarry {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_COMPARE_OPERATION_CODE if set_condition_flags => Some(ArmDataProcessingImmediateOpcode::Compare {
            source_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_TEST_OPERATION_CODE if set_condition_flags => Some(ArmDataProcessingImmediateOpcode::Test {
            source_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_TEST_EQUIVALENCE_OPERATION_CODE if set_condition_flags => Some(ArmDataProcessingImmediateOpcode::TestEquivalence {
            source_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_COMPARE_NEGATIVE_OPERATION_CODE if set_condition_flags => Some(ArmDataProcessingImmediateOpcode::CompareNegative {
            source_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_INCLUSIVE_OR_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::InclusiveOr {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_MOVE_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::Move {
            set_condition_flags,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_BIT_CLEAR_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::BitClear {
            set_condition_flags,
            source_register_index,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_MOVE_NOT_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::MoveNot {
            set_condition_flags,
            destination_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{ArmDataProcessingImmediateOpcode, decode_arm_data_processing_immediate_opcode};

    #[test]
    fn decodes_supported_immediate_data_processing_opcodes() {
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE212_1480),
            Some(ArmDataProcessingImmediateOpcode::And {
                set_condition_flags: true,
                source_register_index: 2,
                destination_register_index: 1,
                rotate_right_bits: 8,
                immediate_value: 0x80,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE225_4007),
            Some(ArmDataProcessingImmediateOpcode::ExclusiveOr {
                set_condition_flags: false,
                source_register_index: 5,
                destination_register_index: 4,
                rotate_right_bits: 0,
                immediate_value: 7,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE292_1001),
            Some(ArmDataProcessingImmediateOpcode::Add {
                set_condition_flags: true,
                source_register_index: 2,
                destination_register_index: 1,
                rotate_right_bits: 0,
                immediate_value: 1,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE245_4007),
            Some(ArmDataProcessingImmediateOpcode::Subtract {
                set_condition_flags: false,
                source_register_index: 5,
                destination_register_index: 4,
                rotate_right_bits: 0,
                immediate_value: 7,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE273_2002),
            Some(ArmDataProcessingImmediateOpcode::ReverseSubtract {
                set_condition_flags: true,
                source_register_index: 3,
                destination_register_index: 2,
                rotate_right_bits: 0,
                immediate_value: 2,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE2B2_1001),
            Some(ArmDataProcessingImmediateOpcode::AddWithCarry {
                set_condition_flags: true,
                source_register_index: 2,
                destination_register_index: 1,
                rotate_right_bits: 0,
                immediate_value: 1,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE2C5_4007),
            Some(ArmDataProcessingImmediateOpcode::SubtractWithCarry {
                set_condition_flags: false,
                source_register_index: 5,
                destination_register_index: 4,
                rotate_right_bits: 0,
                immediate_value: 7,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE2F5_4007),
            Some(ArmDataProcessingImmediateOpcode::ReverseSubtractWithCarry {
                set_condition_flags: true,
                source_register_index: 5,
                destination_register_index: 4,
                rotate_right_bits: 0,
                immediate_value: 7,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE353_0001),
            Some(ArmDataProcessingImmediateOpcode::Compare {
                source_register_index: 3,
                rotate_right_bits: 0,
                immediate_value: 1,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE313_0001),
            Some(ArmDataProcessingImmediateOpcode::Test {
                source_register_index: 3,
                rotate_right_bits: 0,
                immediate_value: 1,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE336_0002),
            Some(ArmDataProcessingImmediateOpcode::TestEquivalence {
                source_register_index: 6,
                rotate_right_bits: 0,
                immediate_value: 2,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE373_0001),
            Some(ArmDataProcessingImmediateOpcode::CompareNegative {
                source_register_index: 3,
                rotate_right_bits: 0,
                immediate_value: 1,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE389_8020),
            Some(ArmDataProcessingImmediateOpcode::InclusiveOr {
                set_condition_flags: false,
                source_register_index: 9,
                destination_register_index: 8,
                rotate_right_bits: 0,
                immediate_value: 0x20,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE3B0_1480),
            Some(ArmDataProcessingImmediateOpcode::Move {
                set_condition_flags: true,
                destination_register_index: 1,
                rotate_right_bits: 8,
                immediate_value: 0x80,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE3DA_7040),
            Some(ArmDataProcessingImmediateOpcode::BitClear {
                set_condition_flags: true,
                source_register_index: 10,
                destination_register_index: 7,
                rotate_right_bits: 0,
                immediate_value: 0x40,
            })
        );
        assert_eq!(
            decode_arm_data_processing_immediate_opcode(0xE3E0_10F0),
            Some(ArmDataProcessingImmediateOpcode::MoveNot {
                set_condition_flags: false,
                destination_register_index: 1,
                rotate_right_bits: 0,
                immediate_value: 0xF0,
            })
        );
    }

    #[test]
    fn ignores_unsupported_or_non_data_processing_immediate_opcodes() {
        assert_eq!(decode_arm_data_processing_immediate_opcode(0xE320_0001), None);
        assert_eq!(decode_arm_data_processing_immediate_opcode(0xEA00_0001), None);
        assert_eq!(decode_arm_data_processing_immediate_opcode(0xE340_0001), None);
        assert_eq!(decode_arm_data_processing_immediate_opcode(0xE360_0001), None);
    }
}
