use crate::Arm7tdmiMemoryAccessWidth;

const ARM_SINGLE_DATA_SWAP_CLASS_MASK: u32 = 0x0FB0_0FF0;
const ARM_SINGLE_DATA_SWAP_CLASS_BITS: u32 = 0x0100_0090;
const ARM_SINGLE_DATA_SWAP_BYTE_ACCESS_BIT: u32 = 1 << 22;
const ARM_SINGLE_DATA_SWAP_BASE_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_SINGLE_DATA_SWAP_DESTINATION_REGISTER_MASK: u32 = 0x0000_F000;
const ARM_SINGLE_DATA_SWAP_SOURCE_REGISTER_MASK: u32 = 0x0000_000F;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Arm7tdmiArmSingleDataSwapOpcode {
    pub base_register_index: usize,
    pub destination_register_index: usize,
    pub source_register_index: usize,
    pub access_width: Arm7tdmiMemoryAccessWidth,
}

pub(crate) fn decode_arm7tdmi_arm_single_data_swap_opcode(opcode: u32) -> Option<Arm7tdmiArmSingleDataSwapOpcode> {
    if opcode & ARM_SINGLE_DATA_SWAP_CLASS_MASK != ARM_SINGLE_DATA_SWAP_CLASS_BITS {
        return None;
    }

    Some(Arm7tdmiArmSingleDataSwapOpcode {
        base_register_index: ((opcode & ARM_SINGLE_DATA_SWAP_BASE_REGISTER_MASK) >> 16) as usize,
        destination_register_index: ((opcode & ARM_SINGLE_DATA_SWAP_DESTINATION_REGISTER_MASK) >> 12) as usize,
        source_register_index: (opcode & ARM_SINGLE_DATA_SWAP_SOURCE_REGISTER_MASK) as usize,
        access_width: if opcode & ARM_SINGLE_DATA_SWAP_BYTE_ACCESS_BIT == 0 {
            Arm7tdmiMemoryAccessWidth::Word
        } else {
            Arm7tdmiMemoryAccessWidth::Byte
        },
    })
}

#[cfg(test)]
mod tests {
    use super::{Arm7tdmiArmSingleDataSwapOpcode, decode_arm7tdmi_arm_single_data_swap_opcode};
    use crate::Arm7tdmiMemoryAccessWidth;

    #[test]
    fn decodes_word_and_byte_single_data_swap_opcodes() {
        assert_eq!(
            decode_arm7tdmi_arm_single_data_swap_opcode(0xE102_1093),
            Some(Arm7tdmiArmSingleDataSwapOpcode {
                base_register_index: 2,
                destination_register_index: 1,
                source_register_index: 3,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_single_data_swap_opcode(0xE146_5097),
            Some(Arm7tdmiArmSingleDataSwapOpcode {
                base_register_index: 6,
                destination_register_index: 5,
                source_register_index: 7,
                access_width: Arm7tdmiMemoryAccessWidth::Byte,
            })
        );
    }

    #[test]
    fn ignores_non_matching_and_reserved_single_data_swap_opcodes() {
        assert_eq!(decode_arm7tdmi_arm_single_data_swap_opcode(0xE592_1000), None);
        assert_eq!(decode_arm7tdmi_arm_single_data_swap_opcode(0xE102_1193), None);
    }
}
