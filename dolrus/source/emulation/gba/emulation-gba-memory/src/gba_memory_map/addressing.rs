use common_errors::DolrusError;
use emulation_gba_cartridge::GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT;

use super::{
    GBA_BIOS_END_ADDRESS, GBA_EWRAM_START_ADDRESS, GBA_GAME_PAK_ROM0_END_ADDRESS, GBA_GAME_PAK_ROM0_START_ADDRESS, GBA_GAME_PAK_ROM1_END_ADDRESS,
    GBA_GAME_PAK_ROM1_START_ADDRESS, GBA_GAME_PAK_ROM2_END_ADDRESS, GBA_GAME_PAK_ROM2_EX_END_ADDRESS, GBA_GAME_PAK_ROM2_EX_START_ADDRESS,
    GBA_GAME_PAK_ROM2_START_ADDRESS, GBA_GAME_PAK_SAVE_END_ADDRESS, GBA_GAME_PAK_SAVE_START_ADDRESS, GBA_IO_START_ADDRESS, GBA_OAM_BYTE_COUNT,
    GBA_OAM_END_ADDRESS, GBA_OAM_START_ADDRESS, GBA_PALETTE_RAM_END_ADDRESS, GBA_PALETTE_RAM_START_ADDRESS, GBA_VRAM_END_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK,
    GBA_VRAM_START_ADDRESS,
};

pub(super) const fn is_unmapped_low_memory_address(address: u32) -> bool {
    address > GBA_BIOS_END_ADDRESS && address < GBA_EWRAM_START_ADDRESS
}

pub(super) const fn is_bios_address(address: u32) -> bool {
    address <= GBA_BIOS_END_ADDRESS
}

pub(super) fn is_palette_ram_address(address: u32) -> bool {
    (GBA_PALETTE_RAM_START_ADDRESS..=GBA_PALETTE_RAM_END_ADDRESS).contains(&address)
}

pub(super) fn is_vram_address(address: u32) -> bool {
    (GBA_VRAM_START_ADDRESS..=GBA_VRAM_END_ADDRESS).contains(&address)
}

pub(super) fn is_oam_address(address: u32) -> bool {
    (GBA_OAM_START_ADDRESS..=GBA_OAM_END_ADDRESS).contains(&address)
}

pub(super) fn is_game_pak_save_address(address: u32) -> bool {
    (GBA_GAME_PAK_SAVE_START_ADDRESS..=GBA_GAME_PAK_SAVE_END_ADDRESS).contains(&address)
}

pub(super) fn is_io_address(address: u32) -> bool {
    (GBA_IO_START_ADDRESS..=super::GBA_IO_END_ADDRESS).contains(&address)
}

pub(super) fn is_game_pak_rom2_ex_address(address: u32) -> bool {
    (GBA_GAME_PAK_ROM2_EX_START_ADDRESS..=GBA_GAME_PAK_ROM2_EX_END_ADDRESS).contains(&address)
}

pub(super) fn translate_game_pak_cartridge_local_address(address: u32) -> Option<u32> {
    if (GBA_GAME_PAK_ROM0_START_ADDRESS..=GBA_GAME_PAK_ROM0_END_ADDRESS).contains(&address) {
        return Some(address - GBA_GAME_PAK_ROM0_START_ADDRESS);
    }
    if (GBA_GAME_PAK_ROM1_START_ADDRESS..=GBA_GAME_PAK_ROM1_END_ADDRESS).contains(&address) {
        return Some(address - GBA_GAME_PAK_ROM1_START_ADDRESS);
    }
    if (GBA_GAME_PAK_ROM2_START_ADDRESS..=GBA_GAME_PAK_ROM2_END_ADDRESS).contains(&address) {
        return Some(address - GBA_GAME_PAK_ROM2_START_ADDRESS);
    }
    if (GBA_GAME_PAK_ROM2_EX_START_ADDRESS..=GBA_GAME_PAK_ROM2_EX_END_ADDRESS).contains(&address) {
        return Some(address - GBA_GAME_PAK_ROM2_EX_START_ADDRESS);
    }
    if (GBA_GAME_PAK_SAVE_START_ADDRESS..=GBA_GAME_PAK_SAVE_END_ADDRESS).contains(&address) {
        return Some(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + (address - GBA_GAME_PAK_SAVE_START_ADDRESS));
    }

    None
}

pub(super) fn io_local_address(aligned_address: u32) -> Result<u32, DolrusError> {
    aligned_address
        .checked_sub(GBA_IO_START_ADDRESS)
        .ok_or_else(|| {
            DolrusError::new(format!(
                "GBA IO access at 0x{aligned_address:08X} is below the IO window start 0x{GBA_IO_START_ADDRESS:08X}"
            ))
        })
}

pub(super) fn offset_address(
    base_address: u32,
    offset: u32,
) -> Result<u32, DolrusError> {
    base_address
        .checked_add(offset)
        .ok_or_else(|| DolrusError::new(format!("GBA memory address 0x{base_address:08X} overflowed by 0x{offset:08X}")))
}

pub(super) fn video_ram_address(byte_offset: u32) -> Result<u32, DolrusError> {
    if byte_offset > GBA_VRAM_LOCAL_WINDOW_MASK {
        return Err(DolrusError::new(format!(
            "gba video RAM byte offset 0x{byte_offset:08X} is out of range; valid offsets are 0x00000000..0x{GBA_VRAM_LOCAL_WINDOW_MASK:08X}"
        )));
    }

    offset_address(GBA_VRAM_START_ADDRESS, byte_offset)
}

pub(super) fn object_attribute_address(byte_offset: u32) -> Result<u32, DolrusError> {
    if byte_offset as usize >= GBA_OAM_BYTE_COUNT {
        return Err(DolrusError::new(format!(
            "gba object attribute byte offset 0x{byte_offset:08X} is out of range; valid offsets are 0x00000000..0x{:08X}",
            GBA_OAM_BYTE_COUNT - 1
        )));
    }

    offset_address(GBA_OAM_START_ADDRESS, byte_offset)
}
