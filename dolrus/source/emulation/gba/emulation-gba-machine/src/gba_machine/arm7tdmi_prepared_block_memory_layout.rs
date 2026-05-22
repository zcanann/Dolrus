use emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout;

use super::arm7tdmi_decode_cache::{CachedDecodedInstruction, DecodedHandlerKind};

const ARM_BLOCK_DATA_TRANSFER_CLASS_MASK: u32 = 0x0E00_0000;
const ARM_BLOCK_DATA_TRANSFER_CLASS_BITS: u32 = 0x0800_0000;
const ARM_BLOCK_DATA_TRANSFER_PRE_INDEX_BIT: u32 = 1 << 24;
const ARM_BLOCK_DATA_TRANSFER_INCREMENT_ADDRESS_BIT: u32 = 1 << 23;
const ARM_BLOCK_DATA_TRANSFER_SPECIAL_REGISTER_BANK_BIT: u32 = 1 << 22;
const ARM_BLOCK_DATA_TRANSFER_WRITEBACK_BIT: u32 = 1 << 21;
const ARM_BLOCK_DATA_TRANSFER_LOAD_BIT: u32 = 1 << 20;
const ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_SHIFT: u32 = 16;
const ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_BLOCK_DATA_TRANSFER_REGISTER_LIST_MASK: u32 = 0x0000_FFFF;

pub(in crate::gba_machine) fn prepared_arm_block_transfer_layout_matches_current_instruction(
    cached_decoded_instruction: CachedDecodedInstruction,
    base_register_index: u8,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
) -> bool {
    if cached_decoded_instruction.handler_kind != DecodedHandlerKind::ArmBlockDataTransfer {
        return false;
    }
    let opcode_bits = cached_decoded_instruction.raw_opcode_bits;
    if opcode_bits & ARM_BLOCK_DATA_TRANSFER_CLASS_MASK != ARM_BLOCK_DATA_TRANSFER_CLASS_BITS {
        return false;
    }
    if opcode_bits & ARM_BLOCK_DATA_TRANSFER_SPECIAL_REGISTER_BANK_BIT != 0 {
        return false;
    }
    let opcode_base_register_index = ((opcode_bits & ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_MASK) >> ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_SHIFT) as u8;
    if opcode_base_register_index != base_register_index {
        return false;
    }
    if (opcode_bits & ARM_BLOCK_DATA_TRANSFER_REGISTER_LIST_MASK) as u16 != memory_effect_layout.data_register_mask() {
        return false;
    }
    let opcode_is_load = opcode_bits & ARM_BLOCK_DATA_TRANSFER_LOAD_BIT != 0;
    if opcode_is_load != memory_effect_layout.is_read_effect() {
        return false;
    }
    if (opcode_bits & ARM_BLOCK_DATA_TRANSFER_INCREMENT_ADDRESS_BIT != 0) != memory_effect_layout.block_transfer_increments_address() {
        return false;
    }
    if (opcode_bits & ARM_BLOCK_DATA_TRANSFER_PRE_INDEX_BIT != 0) != memory_effect_layout.block_transfer_pre_indexes() {
        return false;
    }
    (opcode_bits & ARM_BLOCK_DATA_TRANSFER_WRITEBACK_BIT != 0) == memory_effect_layout.block_transfer_writes_back()
}
