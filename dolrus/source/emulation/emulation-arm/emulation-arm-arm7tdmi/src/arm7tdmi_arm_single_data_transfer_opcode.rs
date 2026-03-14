use emulation_arm_interpreter::{ArmShiftedRegisterOperandSpec, decode_arm_shifted_register_operand_spec};

use crate::Arm7tdmiMemoryAccessWidth;

const ARM_SINGLE_DATA_TRANSFER_CLASS_MASK: u32 = 0x0C00_0000;
const ARM_SINGLE_DATA_TRANSFER_CLASS_BITS: u32 = 0x0400_0000;
const ARM_SINGLE_DATA_TRANSFER_REGISTER_OFFSET_BIT: u32 = 1 << 25;
const ARM_SINGLE_DATA_TRANSFER_PRE_INDEX_BIT: u32 = 1 << 24;
const ARM_SINGLE_DATA_TRANSFER_ADD_OFFSET_BIT: u32 = 1 << 23;
const ARM_SINGLE_DATA_TRANSFER_BYTE_ACCESS_BIT: u32 = 1 << 22;
const ARM_SINGLE_DATA_TRANSFER_WRITEBACK_BIT: u32 = 1 << 21;
const ARM_SINGLE_DATA_TRANSFER_LOAD_BIT: u32 = 1 << 20;
const ARM_SINGLE_DATA_TRANSFER_BASE_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_SINGLE_DATA_TRANSFER_DESTINATION_REGISTER_MASK: u32 = 0x0000_F000;
const ARM_SINGLE_DATA_TRANSFER_IMMEDIATE_OFFSET_MASK: u32 = 0x0000_0FFF;
const ARM_SINGLE_DATA_TRANSFER_REGISTER_OFFSET_RESERVED_BIT: u32 = 1 << 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Arm7tdmiArmSingleDataTransferOpcode {
    Load {
        base_register_index: usize,
        destination_register_index: usize,
        access_width: Arm7tdmiMemoryAccessWidth,
        add_offset: bool,
        pre_index: bool,
        writeback: bool,
        offset: Arm7tdmiArmSingleDataTransferOffset,
    },
    Store {
        base_register_index: usize,
        source_register_index: usize,
        access_width: Arm7tdmiMemoryAccessWidth,
        add_offset: bool,
        pre_index: bool,
        writeback: bool,
        offset: Arm7tdmiArmSingleDataTransferOffset,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Arm7tdmiArmSingleDataTransferOffset {
    Immediate(u32),
    Register(ArmShiftedRegisterOperandSpec),
}

pub(crate) fn decode_arm7tdmi_arm_single_data_transfer_opcode(opcode: u32) -> Option<Arm7tdmiArmSingleDataTransferOpcode> {
    if opcode & ARM_SINGLE_DATA_TRANSFER_CLASS_MASK != ARM_SINGLE_DATA_TRANSFER_CLASS_BITS {
        return None;
    }

    let uses_register_offset = opcode & ARM_SINGLE_DATA_TRANSFER_REGISTER_OFFSET_BIT != 0;
    let pre_index = opcode & ARM_SINGLE_DATA_TRANSFER_PRE_INDEX_BIT != 0;
    let add_offset = opcode & ARM_SINGLE_DATA_TRANSFER_ADD_OFFSET_BIT != 0;
    let byte_access = opcode & ARM_SINGLE_DATA_TRANSFER_BYTE_ACCESS_BIT != 0;
    let writeback_bit = opcode & ARM_SINGLE_DATA_TRANSFER_WRITEBACK_BIT != 0;
    let load = opcode & ARM_SINGLE_DATA_TRANSFER_LOAD_BIT != 0;
    // ARMv4T uses post-indexed `W=1` encodings for translated accesses. The
    // current ARM7TDMI memory seam does not distinguish privileged memory
    // translation, so both post-indexed forms share the same writeback path.
    let writeback = if pre_index { writeback_bit } else { true };

    let base_register_index = ((opcode & ARM_SINGLE_DATA_TRANSFER_BASE_REGISTER_MASK) >> 16) as usize;
    let destination_register_index = ((opcode & ARM_SINGLE_DATA_TRANSFER_DESTINATION_REGISTER_MASK) >> 12) as usize;
    let access_width = if byte_access {
        Arm7tdmiMemoryAccessWidth::Byte
    } else {
        Arm7tdmiMemoryAccessWidth::Word
    };

    let offset = if uses_register_offset {
        if opcode & ARM_SINGLE_DATA_TRANSFER_REGISTER_OFFSET_RESERVED_BIT != 0 {
            return None;
        }

        Arm7tdmiArmSingleDataTransferOffset::Register(decode_arm_shifted_register_operand_spec(opcode)?)
    } else {
        Arm7tdmiArmSingleDataTransferOffset::Immediate(opcode & ARM_SINGLE_DATA_TRANSFER_IMMEDIATE_OFFSET_MASK)
    };

    if load {
        Some(Arm7tdmiArmSingleDataTransferOpcode::Load {
            base_register_index,
            destination_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset,
        })
    } else {
        Some(Arm7tdmiArmSingleDataTransferOpcode::Store {
            base_register_index,
            source_register_index: destination_register_index,
            access_width,
            add_offset,
            pre_index,
            writeback,
            offset,
        })
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_interpreter::{ArmShiftAmount, ArmShiftType, ArmShiftedRegisterOperandSpec};

    use super::{Arm7tdmiArmSingleDataTransferOffset, Arm7tdmiArmSingleDataTransferOpcode, decode_arm7tdmi_arm_single_data_transfer_opcode};
    use crate::Arm7tdmiMemoryAccessWidth;

    #[test]
    fn decodes_immediate_register_offset_and_translated_word_and_byte_transfers() {
        assert_eq!(
            decode_arm7tdmi_arm_single_data_transfer_opcode(0xE5B2_1034),
            Some(Arm7tdmiArmSingleDataTransferOpcode::Load {
                base_register_index: 2,
                destination_register_index: 1,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
                add_offset: true,
                pre_index: true,
                writeback: true,
                offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(0x34),
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_single_data_transfer_opcode(0xE762_1063),
            Some(Arm7tdmiArmSingleDataTransferOpcode::Store {
                base_register_index: 2,
                source_register_index: 1,
                access_width: Arm7tdmiMemoryAccessWidth::Byte,
                add_offset: false,
                pre_index: true,
                writeback: true,
                offset: Arm7tdmiArmSingleDataTransferOffset::Register(ArmShiftedRegisterOperandSpec {
                    source_register_index: 3,
                    shift_type: ArmShiftType::RotateRight,
                    shift_amount: ArmShiftAmount::Immediate(0),
                }),
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_single_data_transfer_opcode(0xE443_4020),
            Some(Arm7tdmiArmSingleDataTransferOpcode::Store {
                base_register_index: 3,
                source_register_index: 4,
                access_width: Arm7tdmiMemoryAccessWidth::Byte,
                add_offset: false,
                pre_index: false,
                writeback: true,
                offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(0x20),
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_single_data_transfer_opcode(0xE4B2_1004),
            Some(Arm7tdmiArmSingleDataTransferOpcode::Load {
                base_register_index: 2,
                destination_register_index: 1,
                access_width: Arm7tdmiMemoryAccessWidth::Word,
                add_offset: true,
                pre_index: false,
                writeback: true,
                offset: Arm7tdmiArmSingleDataTransferOffset::Immediate(0x4),
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_single_data_transfer_opcode(0xE6E2_1003),
            Some(Arm7tdmiArmSingleDataTransferOpcode::Store {
                base_register_index: 2,
                source_register_index: 1,
                access_width: Arm7tdmiMemoryAccessWidth::Byte,
                add_offset: true,
                pre_index: false,
                writeback: true,
                offset: Arm7tdmiArmSingleDataTransferOffset::Register(ArmShiftedRegisterOperandSpec {
                    source_register_index: 3,
                    shift_type: ArmShiftType::LogicalLeft,
                    shift_amount: ArmShiftAmount::Immediate(0),
                }),
            })
        );
    }

    #[test]
    fn rejects_non_matching_and_register_shift_offset_opcodes_with_reserved_bits() {
        assert_eq!(decode_arm7tdmi_arm_single_data_transfer_opcode(0xE3A0_0001), None);
        assert_eq!(decode_arm7tdmi_arm_single_data_transfer_opcode(0xE792_6117), None);
    }
}
