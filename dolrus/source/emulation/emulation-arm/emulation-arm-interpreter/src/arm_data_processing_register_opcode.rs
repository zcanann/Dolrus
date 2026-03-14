use crate::arm_shifted_register_operand::{ArmShiftedRegisterOperandSpec, decode_arm_shifted_register_operand_spec};

const ARM_DATA_PROCESSING_REGISTER_CLASS_MASK: u32 = 0x0E00_0000;
const ARM_DATA_PROCESSING_REGISTER_CLASS_BITS: u32 = 0x0000_0000;
const ARM_DATA_PROCESSING_OPERATION_CODE_MASK: u32 = 0x01E0_0000;
const ARM_DATA_PROCESSING_SET_FLAGS_BIT: u32 = 1 << 20;
const ARM_DATA_PROCESSING_SOURCE_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_DATA_PROCESSING_DESTINATION_REGISTER_MASK: u32 = 0x0000_F000;

const ARM_DATA_PROCESSING_SUBTRACT_OPERATION_CODE: u8 = 0x2;
const ARM_DATA_PROCESSING_ADD_OPERATION_CODE: u8 = 0x4;
const ARM_DATA_PROCESSING_COMPARE_OPERATION_CODE: u8 = 0xA;
const ARM_DATA_PROCESSING_MOVE_OPERATION_CODE: u8 = 0xD;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArmDataProcessingRegisterOpcode {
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
    Compare {
        source_register_index: usize,
        shifted_operand_spec: ArmShiftedRegisterOperandSpec,
    },
    Move {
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
        ARM_DATA_PROCESSING_COMPARE_OPERATION_CODE if set_condition_flags => Some(ArmDataProcessingRegisterOpcode::Compare {
            source_register_index,
            shifted_operand_spec,
        }),
        ARM_DATA_PROCESSING_MOVE_OPERATION_CODE => Some(ArmDataProcessingRegisterOpcode::Move {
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
    }

    #[test]
    fn ignores_non_register_or_unsupported_data_processing_opcodes() {
        assert_eq!(decode_arm_data_processing_register_opcode(0xE292_1001), None);
        assert_eq!(decode_arm_data_processing_register_opcode(0xE181_1002), None);
        assert_eq!(decode_arm_data_processing_register_opcode(0xEA00_0001), None);
        assert_eq!(decode_arm_data_processing_register_opcode(0xE1A0_1092), None);
    }
}
