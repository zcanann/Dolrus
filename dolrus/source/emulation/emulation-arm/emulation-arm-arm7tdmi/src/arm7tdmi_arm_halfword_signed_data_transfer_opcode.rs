const ARM_HALFWORD_SIGNED_DATA_TRANSFER_CLASS_MASK: u32 = 0x0E00_0090;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_CLASS_BITS: u32 = 0x0000_0090;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_IMMEDIATE_OFFSET_BIT: u32 = 1 << 22;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_PRE_INDEX_BIT: u32 = 1 << 24;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_ADD_OFFSET_BIT: u32 = 1 << 23;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_WRITEBACK_BIT: u32 = 1 << 21;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_LOAD_BIT: u32 = 1 << 20;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_BASE_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_DESTINATION_REGISTER_MASK: u32 = 0x0000_F000;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_IMMEDIATE_HIGH_MASK: u32 = 0x0000_0F00;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_OPCODE_MASK: u32 = 0x0000_0060;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_REGISTER_OFFSET_MASK: u32 = 0x0000_000F;

const ARM_HALFWORD_TRANSFER_OPCODE_BITS: u8 = 0b01;
const ARM_SIGNED_BYTE_TRANSFER_OPCODE_BITS: u8 = 0b10;
const ARM_SIGNED_HALFWORD_TRANSFER_OPCODE_BITS: u8 = 0b11;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiArmHalfwordSignedDataTransferOpcode {
    LoadHalfword {
        base_register_index: usize,
        destination_register_index: usize,
        add_offset: bool,
        pre_index: bool,
        writeback: bool,
        offset: Arm7tdmiArmHalfwordSignedDataTransferOffset,
    },
    LoadSignedByte {
        base_register_index: usize,
        destination_register_index: usize,
        add_offset: bool,
        pre_index: bool,
        writeback: bool,
        offset: Arm7tdmiArmHalfwordSignedDataTransferOffset,
    },
    LoadSignedHalfword {
        base_register_index: usize,
        destination_register_index: usize,
        add_offset: bool,
        pre_index: bool,
        writeback: bool,
        offset: Arm7tdmiArmHalfwordSignedDataTransferOffset,
    },
    StoreHalfword {
        base_register_index: usize,
        source_register_index: usize,
        add_offset: bool,
        pre_index: bool,
        writeback: bool,
        offset: Arm7tdmiArmHalfwordSignedDataTransferOffset,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiArmHalfwordSignedDataTransferOffset {
    Immediate(u32),
    Register(usize),
}

pub fn decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(opcode: u32) -> Option<Arm7tdmiArmHalfwordSignedDataTransferOpcode> {
    if opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_CLASS_MASK != ARM_HALFWORD_SIGNED_DATA_TRANSFER_CLASS_BITS {
        return None;
    }

    let uses_immediate_offset = opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_IMMEDIATE_OFFSET_BIT != 0;
    let pre_index = opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_PRE_INDEX_BIT != 0;
    let add_offset = opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_ADD_OFFSET_BIT != 0;
    let writeback_bit = opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_WRITEBACK_BIT != 0;
    let load = opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_LOAD_BIT != 0;
    let writeback = if pre_index {
        writeback_bit
    } else {
        if writeback_bit {
            return None;
        }
        true
    };

    let base_register_index = ((opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_BASE_REGISTER_MASK) >> 16) as usize;
    let destination_register_index = ((opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_DESTINATION_REGISTER_MASK) >> 12) as usize;
    let transfer_opcode_bits = ((opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_OPCODE_MASK) >> 5) as u8;
    let offset = if uses_immediate_offset {
        let immediate_high = (opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_IMMEDIATE_HIGH_MASK) >> 4;
        let immediate_low = opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_REGISTER_OFFSET_MASK;
        Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_high | immediate_low)
    } else {
        Arm7tdmiArmHalfwordSignedDataTransferOffset::Register((opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_REGISTER_OFFSET_MASK) as usize)
    };

    match (load, transfer_opcode_bits) {
        (false, ARM_HALFWORD_TRANSFER_OPCODE_BITS) => Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
            base_register_index,
            source_register_index: destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        }),
        (true, ARM_HALFWORD_TRANSFER_OPCODE_BITS) => Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        }),
        (true, ARM_SIGNED_BYTE_TRANSFER_OPCODE_BITS) => Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        }),
        (true, ARM_SIGNED_HALFWORD_TRANSFER_OPCODE_BITS) => Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
            base_register_index,
            destination_register_index,
            add_offset,
            pre_index,
            writeback,
            offset,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Arm7tdmiArmHalfwordSignedDataTransferOffset, Arm7tdmiArmHalfwordSignedDataTransferOpcode, decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode,
    };

    #[test]
    fn decodes_immediate_and_register_offset_halfword_and_signed_loads() {
        assert_eq!(
            decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(0xE1F2_13B4),
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadHalfword {
                base_register_index: 2,
                destination_register_index: 1,
                add_offset: true,
                pre_index: true,
                writeback: true,
                offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(0x34),
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(0xE195_60D7),
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedByte {
                base_register_index: 5,
                destination_register_index: 6,
                add_offset: true,
                pre_index: true,
                writeback: false,
                offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(7),
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(0xE1D0_10F0),
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
                base_register_index: 0,
                destination_register_index: 1,
                add_offset: true,
                pre_index: true,
                writeback: false,
                offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(0),
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(0xE003_40B5),
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
                base_register_index: 3,
                source_register_index: 4,
                add_offset: false,
                pre_index: false,
                writeback: true,
                offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(5),
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(0xE19F_07FF),
            Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::LoadSignedHalfword {
                base_register_index: 15,
                destination_register_index: 0,
                add_offset: true,
                pre_index: true,
                writeback: false,
                offset: Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(15),
            })
        );
    }

    #[test]
    fn rejects_non_matching_and_invalid_writeback_signed_store_opcodes() {
        assert_eq!(decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(0xE3A0_0001), None);
        assert_eq!(decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(0xE0F2_13B4), None);
        assert_eq!(decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(0xE185_60D7), None);
        assert_eq!(decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(0xE102_1094), None);
    }
}
