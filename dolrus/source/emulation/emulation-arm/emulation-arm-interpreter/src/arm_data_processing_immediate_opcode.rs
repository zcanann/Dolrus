const ARM_DATA_PROCESSING_IMMEDIATE_CLASS_MASK: u32 = 0x0E00_0000;
const ARM_DATA_PROCESSING_IMMEDIATE_CLASS_BITS: u32 = 0x0200_0000;
const ARM_DATA_PROCESSING_OPERATION_CODE_MASK: u32 = 0x01E0_0000;
const ARM_DATA_PROCESSING_SET_FLAGS_BIT: u32 = 1 << 20;
const ARM_DATA_PROCESSING_SOURCE_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_DATA_PROCESSING_DESTINATION_REGISTER_MASK: u32 = 0x0000_F000;
const ARM_DATA_PROCESSING_ROTATE_RIGHT_MASK: u32 = 0x0000_0F00;
const ARM_DATA_PROCESSING_IMMEDIATE_MASK: u32 = 0x0000_00FF;

const ARM_DATA_PROCESSING_SUBTRACT_OPERATION_CODE: u8 = 0x2;
const ARM_DATA_PROCESSING_ADD_OPERATION_CODE: u8 = 0x4;
const ARM_DATA_PROCESSING_COMPARE_OPERATION_CODE: u8 = 0xA;
const ARM_DATA_PROCESSING_MOVE_OPERATION_CODE: u8 = 0xD;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArmDataProcessingImmediateOpcode {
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
    Compare {
        source_register_index: usize,
        rotate_right_bits: u8,
        immediate_value: u8,
    },
    Move {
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
        ARM_DATA_PROCESSING_COMPARE_OPERATION_CODE if set_condition_flags => Some(ArmDataProcessingImmediateOpcode::Compare {
            source_register_index,
            rotate_right_bits,
            immediate_value,
        }),
        ARM_DATA_PROCESSING_MOVE_OPERATION_CODE => Some(ArmDataProcessingImmediateOpcode::Move {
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
            decode_arm_data_processing_immediate_opcode(0xE353_0001),
            Some(ArmDataProcessingImmediateOpcode::Compare {
                source_register_index: 3,
                rotate_right_bits: 0,
                immediate_value: 1,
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
    }

    #[test]
    fn ignores_unsupported_or_non_data_processing_immediate_opcodes() {
        assert_eq!(decode_arm_data_processing_immediate_opcode(0xE380_0001), None);
        assert_eq!(decode_arm_data_processing_immediate_opcode(0xEA00_0001), None);
        assert_eq!(decode_arm_data_processing_immediate_opcode(0xE340_0001), None);
    }
}
