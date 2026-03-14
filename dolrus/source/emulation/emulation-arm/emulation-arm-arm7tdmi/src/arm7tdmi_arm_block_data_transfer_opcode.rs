const ARM_BLOCK_DATA_TRANSFER_CLASS_MASK: u32 = 0x0E00_0000;
const ARM_BLOCK_DATA_TRANSFER_CLASS_BITS: u32 = 0x0800_0000;
const ARM_BLOCK_DATA_TRANSFER_PRE_INDEX_BIT: u32 = 1 << 24;
const ARM_BLOCK_DATA_TRANSFER_ADD_OFFSET_BIT: u32 = 1 << 23;
const ARM_BLOCK_DATA_TRANSFER_SPECIAL_REGISTER_BANK_BIT: u32 = 1 << 22;
const ARM_BLOCK_DATA_TRANSFER_WRITEBACK_BIT: u32 = 1 << 21;
const ARM_BLOCK_DATA_TRANSFER_LOAD_BIT: u32 = 1 << 20;
const ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_BLOCK_DATA_TRANSFER_REGISTER_LIST_MASK: u32 = 0x0000_FFFF;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Arm7tdmiArmBlockDataTransferOpcode {
    Load {
        base_register_index: usize,
        register_list: u16,
        increment_address: bool,
        pre_index: bool,
        special_register_bank: bool,
        writeback: bool,
    },
    Store {
        base_register_index: usize,
        register_list: u16,
        increment_address: bool,
        pre_index: bool,
        special_register_bank: bool,
        writeback: bool,
    },
}

pub(crate) fn decode_arm7tdmi_arm_block_data_transfer_opcode(opcode: u32) -> Option<Arm7tdmiArmBlockDataTransferOpcode> {
    if opcode & ARM_BLOCK_DATA_TRANSFER_CLASS_MASK != ARM_BLOCK_DATA_TRANSFER_CLASS_BITS {
        return None;
    }

    let base_register_index = ((opcode & ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_MASK) >> 16) as usize;
    let register_list = (opcode & ARM_BLOCK_DATA_TRANSFER_REGISTER_LIST_MASK) as u16;
    let increment_address = opcode & ARM_BLOCK_DATA_TRANSFER_ADD_OFFSET_BIT != 0;
    let pre_index = opcode & ARM_BLOCK_DATA_TRANSFER_PRE_INDEX_BIT != 0;
    let special_register_bank = opcode & ARM_BLOCK_DATA_TRANSFER_SPECIAL_REGISTER_BANK_BIT != 0;
    let writeback = opcode & ARM_BLOCK_DATA_TRANSFER_WRITEBACK_BIT != 0;
    let load = opcode & ARM_BLOCK_DATA_TRANSFER_LOAD_BIT != 0;

    if load {
        Some(Arm7tdmiArmBlockDataTransferOpcode::Load {
            base_register_index,
            register_list,
            increment_address,
            pre_index,
            special_register_bank,
            writeback,
        })
    } else {
        Some(Arm7tdmiArmBlockDataTransferOpcode::Store {
            base_register_index,
            register_list,
            increment_address,
            pre_index,
            special_register_bank,
            writeback,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Arm7tdmiArmBlockDataTransferOpcode, decode_arm7tdmi_arm_block_data_transfer_opcode};

    #[test]
    fn decodes_load_and_store_block_data_transfer_opcodes() {
        assert_eq!(
            decode_arm7tdmi_arm_block_data_transfer_opcode(0xE8B0_000E),
            Some(Arm7tdmiArmBlockDataTransferOpcode::Load {
                base_register_index: 0,
                register_list: 0x000E,
                increment_address: true,
                pre_index: false,
                special_register_bank: false,
                writeback: true,
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_block_data_transfer_opcode(0xE92D_4030),
            Some(Arm7tdmiArmBlockDataTransferOpcode::Store {
                base_register_index: 13,
                register_list: 0x4030,
                increment_address: false,
                pre_index: true,
                special_register_bank: false,
                writeback: true,
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_block_data_transfer_opcode(0xE8FD_0001),
            Some(Arm7tdmiArmBlockDataTransferOpcode::Load {
                base_register_index: 13,
                register_list: 0x0001,
                increment_address: true,
                pre_index: false,
                special_register_bank: true,
                writeback: true,
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_block_data_transfer_opcode(0xE9C0_4000),
            Some(Arm7tdmiArmBlockDataTransferOpcode::Store {
                base_register_index: 0,
                register_list: 0x4000,
                increment_address: true,
                pre_index: true,
                special_register_bank: true,
                writeback: false,
            })
        );
    }

    #[test]
    fn accepts_empty_register_lists_and_rejects_other_opcode_classes() {
        assert_eq!(
            decode_arm7tdmi_arm_block_data_transfer_opcode(0xE8B0_0000),
            Some(Arm7tdmiArmBlockDataTransferOpcode::Load {
                base_register_index: 0,
                register_list: 0,
                increment_address: true,
                pre_index: false,
                special_register_bank: false,
                writeback: true,
            })
        );
        assert_eq!(decode_arm7tdmi_arm_block_data_transfer_opcode(0xE590_1000), None);
        assert_eq!(decode_arm7tdmi_arm_block_data_transfer_opcode(0xEA00_0001), None);
    }
}
