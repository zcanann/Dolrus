use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;

pub(in crate::gba_machine) fn checked_thumb_block_transfer_word_address(
    start_address: u32,
    transfer_index: u8,
) -> Option<u32> {
    checked_block_transfer_word_address(start_address, transfer_index)
}

pub(in crate::gba_machine) fn checked_block_transfer_word_address(
    start_address: u32,
    transfer_index: u8,
) -> Option<u32> {
    u32::from(transfer_index)
        .checked_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())
        .and_then(|transfer_byte_offset| start_address.checked_add(transfer_byte_offset))
}

pub(in crate::gba_machine) fn trusted_thumb_block_transfer_word_address(
    start_address: u32,
    transfer_index: u8,
) -> u32 {
    trusted_block_transfer_word_address(start_address, transfer_index)
}

pub(in crate::gba_machine) fn trusted_block_transfer_word_address(
    start_address: u32,
    transfer_index: u8,
) -> u32 {
    start_address.wrapping_add(u32::from(transfer_index) * Arm7tdmiMemoryAccessWidth::Word.byte_count())
}

pub(in crate::gba_machine) fn direct_safe_arm_block_transfer_start_address(
    base_address: u32,
    transferred_bytes: u32,
    increment_address: bool,
    pre_index: bool,
) -> Option<u32> {
    Some(if increment_address {
        if pre_index {
            base_address.wrapping_add(Arm7tdmiMemoryAccessWidth::Word.byte_count())
        } else {
            base_address
        }
    } else if pre_index {
        base_address.wrapping_sub(transferred_bytes)
    } else {
        base_address
            .wrapping_sub(transferred_bytes)
            .wrapping_add(Arm7tdmiMemoryAccessWidth::Word.byte_count())
    })
}

pub(in crate::gba_machine) fn direct_safe_arm_block_transfer_writeback_value(
    base_address: u32,
    transferred_bytes: u32,
    increment_address: bool,
) -> u32 {
    if increment_address {
        base_address.wrapping_add(transferred_bytes)
    } else {
        base_address.wrapping_sub(transferred_bytes)
    }
}
