use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_cartridge::{GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT, GbaCartridgeSaveType};
use emulation_gba_firmware::{GBA_FIRMWARE_BIOS_BYTE_COUNT, GBA_OFFICIAL_BIOS_CHECKSUM};
use emulation_gba_io::{
    GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET,
    GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET,
};

use crate::gba_memory_map_test_support::{
    begin_dma_eeprom_read, build_test_cartridge_rom, build_test_cartridge_rom_with_rtc_signature, build_test_cartridge_rom_with_save_signature,
    expected_open_bus_byte, read_dma_eeprom_block, write_dma_eeprom_block,
};
use crate::{
    GbaMemoryMap, GbaMemoryMapDirectSafeBulkCopyDestinationSurface, GbaMemoryMapDirectSafeBulkCopySourceSurface, GbaMemoryMapDirectSafeBulkCopySurface,
    GbaMemoryMapDirectSafeBulkFillSurface, GbaMemoryMapDirectSafeLoadSurface, GbaMemoryMapDirectSafeStoreSurface,
};

const GBA_OAM_BYTE_COUNT: u32 = 0x0000_0400;

#[test]
fn routes_the_bios_window_through_the_gba_firmware_device() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&GBA_OFFICIAL_BIOS_CHECKSUM.to_le_bytes());

    memory_map.load_bios_bytes(&bios_bytes).unwrap();

    assert_eq!(memory_map.read_u8(0x0000_0002).unwrap(), 0xAE);
    memory_map.write_u8(0x0000_0000, 0xAA).unwrap();
    memory_map
        .store(0x0000_0000, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)
        .unwrap();

    assert_eq!(memory_map.read_u8(0x0000_0000).unwrap(), 0x7F);
    assert_eq!(memory_map.read_u8(0x0000_0001).unwrap(), 0x18);
}

#[test]
fn cpu_visible_bios_loads_normalize_high_bus_aliases() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&GBA_OFFICIAL_BIOS_CHECKSUM.to_le_bytes());
    bios_bytes[0x1568..0x156C].copy_from_slice(&0xA1B2_C3D4u32.to_le_bytes());

    memory_map.load_bios_bytes(&bios_bytes).unwrap();

    assert_eq!(
        memory_map
            .load_cpu_visible_bios_value(0x8000_1568, Arm7tdmiMemoryAccessWidth::Word, true)
            .unwrap(),
        0xA1B2_C3D4
    );
    assert_eq!(
        memory_map
            .load_cpu_visible_bios_value(0x5000_156A, Arm7tdmiMemoryAccessWidth::Halfword, true)
            .unwrap(),
        0xA1B2
    );
}

#[test]
fn ignores_bios_stores_when_no_bios_is_loaded() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map.write_u8(0x0000_0001, 0xAA).unwrap();
    memory_map
        .store(0x0000_0000, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)
        .unwrap();

    assert_eq!(memory_map.read_u8(0x0000_0000).unwrap(), 0x00);
    assert_eq!(memory_map.read_u8(0x0000_0001).unwrap(), 0x00);
}

#[test]
fn reports_loaded_bios_and_cartridge_presence() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&GBA_OFFICIAL_BIOS_CHECKSUM.to_le_bytes());

    assert!(!memory_map.bios_loaded().unwrap());
    assert!(!memory_map.cartridge_rom_loaded());

    memory_map.load_bios_bytes(&bios_bytes).unwrap();
    memory_map
        .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
        .unwrap();

    assert!(memory_map.bios_loaded().unwrap());
    assert!(memory_map.cartridge_rom_loaded());
}

#[test]
fn mirrors_ewram_across_the_full_bus_window() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map.write_u8(0x0204_0001, 0x5A).unwrap();

    assert_eq!(memory_map.read_u8(0x0200_0001).unwrap(), 0x5A);
}

#[test]
fn mirrors_iwram_across_the_full_bus_window() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map.write_u8(0x0300_8003, 0xC3).unwrap();

    assert_eq!(memory_map.read_u8(0x0300_0003).unwrap(), 0xC3);
}

#[test]
fn direct_safe_bulk_fill_writes_contiguous_work_ram_words() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let surface = memory_map
        .direct_safe_bulk_fill_surface(0x0200_0010, Arm7tdmiMemoryAccessWidth::Word, 3)
        .unwrap();

    assert_eq!(surface, GbaMemoryMapDirectSafeBulkFillSurface::Ewram { local_address: 0x10 });

    memory_map
        .fill_direct_safe_bulk_value(surface, Arm7tdmiMemoryAccessWidth::Word, 3, 0x1122_3344)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0200_0010, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1122_3344
    );
    assert_eq!(
        memory_map
            .load(0x0200_0014, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1122_3344
    );
    assert_eq!(
        memory_map
            .load(0x0200_0018, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1122_3344
    );
    assert_eq!(
        memory_map
            .load(0x0200_001C, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x0000_0000
    );
}

#[test]
fn direct_safe_bulk_fill_rejects_mirrored_work_ram_wraps() {
    let memory_map = GbaMemoryMap::new().unwrap();

    assert_eq!(memory_map.direct_safe_bulk_fill_surface(0x0203_FFFC, Arm7tdmiMemoryAccessWidth::Word, 2), None);
    assert_eq!(
        memory_map.direct_safe_bulk_fill_surface(0x0300_7FFE, Arm7tdmiMemoryAccessWidth::Halfword, 2),
        None
    );
}

#[test]
fn direct_safe_bulk_copy_copies_contiguous_work_ram_words() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    memory_map
        .store(0x0200_0010, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)
        .unwrap();
    memory_map
        .store(0x0200_0014, Arm7tdmiMemoryAccessWidth::Word, 0x5566_7788)
        .unwrap();
    memory_map
        .store(0x0200_0018, Arm7tdmiMemoryAccessWidth::Word, 0x99AA_BBCC)
        .unwrap();

    let surface = memory_map
        .direct_safe_bulk_copy_surface(0x0200_0010, 0x0300_0020, Arm7tdmiMemoryAccessWidth::Word, 3)
        .unwrap();

    assert_eq!(
        surface,
        GbaMemoryMapDirectSafeBulkCopySurface::new(
            GbaMemoryMapDirectSafeBulkCopySourceSurface::Ewram { local_address: 0x10 },
            GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Iwram { local_address: 0x20 },
        )
    );

    memory_map
        .copy_direct_safe_bulk_value(surface, Arm7tdmiMemoryAccessWidth::Word, 3)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0300_0020, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1122_3344
    );
    assert_eq!(
        memory_map
            .load(0x0300_0024, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x5566_7788
    );
    assert_eq!(
        memory_map
            .load(0x0300_0028, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x99AA_BBCC
    );
}

#[test]
fn direct_safe_bulk_copy_can_copy_same_work_ram_region_without_allocation() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    memory_map
        .store(0x0200_0010, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)
        .unwrap();
    memory_map
        .store(0x0200_0014, Arm7tdmiMemoryAccessWidth::Word, 0x5566_7788)
        .unwrap();

    let same_region_surface = memory_map
        .direct_safe_bulk_copy_surface(0x0200_0010, 0x0200_0040, Arm7tdmiMemoryAccessWidth::Word, 2)
        .unwrap();
    assert_eq!(
        memory_map
            .load_direct_safe_bulk_copy_last_word(same_region_surface, 8)
            .unwrap(),
        0x5566_7788
    );
    memory_map
        .copy_direct_safe_bulk_value_without_allocation(same_region_surface, Arm7tdmiMemoryAccessWidth::Word, 2)
        .unwrap();
    assert_eq!(
        memory_map
            .load(0x0200_0040, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1122_3344
    );
    assert_eq!(
        memory_map
            .load(0x0200_0044, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x5566_7788
    );

    let cross_region_surface = memory_map
        .direct_safe_bulk_copy_surface(0x0200_0010, 0x0300_0040, Arm7tdmiMemoryAccessWidth::Word, 2)
        .unwrap();
    assert_eq!(
        memory_map
            .load_direct_safe_bulk_copy_last_word(cross_region_surface, 8)
            .unwrap(),
        0x5566_7788
    );
    memory_map
        .copy_direct_safe_bulk_value_without_allocation(cross_region_surface, Arm7tdmiMemoryAccessWidth::Word, 2)
        .unwrap();
    assert_eq!(
        memory_map
            .load(0x0300_0040, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1122_3344
    );
    assert_eq!(
        memory_map
            .load(0x0300_0044, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x5566_7788
    );

    memory_map
        .store(0x0300_0080, Arm7tdmiMemoryAccessWidth::Word, 0xAABB_CCDD)
        .unwrap();
    memory_map
        .store(0x0300_0084, Arm7tdmiMemoryAccessWidth::Word, 0xEEFF_0011)
        .unwrap();
    let reverse_cross_region_surface = memory_map
        .direct_safe_bulk_copy_surface(0x0300_0080, 0x0200_0060, Arm7tdmiMemoryAccessWidth::Word, 2)
        .unwrap();
    memory_map
        .copy_direct_safe_bulk_value_without_allocation(reverse_cross_region_surface, Arm7tdmiMemoryAccessWidth::Word, 2)
        .unwrap();
    assert_eq!(
        memory_map
            .load(0x0200_0060, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0xAABB_CCDD
    );
    assert_eq!(
        memory_map
            .load(0x0200_0064, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0xEEFF_0011
    );
}

#[test]
fn direct_safe_bulk_copy_copies_common_case_rom_to_work_ram_words() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x1234..0x123C].copy_from_slice(&[0x44, 0x33, 0x22, 0x11, 0x88, 0x77, 0x66, 0x55]);
    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    let surface = memory_map
        .direct_safe_bulk_copy_surface(0x0800_1234, 0x0200_0040, Arm7tdmiMemoryAccessWidth::Word, 2)
        .unwrap();

    assert_eq!(
        surface,
        GbaMemoryMapDirectSafeBulkCopySurface::new(
            GbaMemoryMapDirectSafeBulkCopySourceSurface::Rom {
                cartridge_local_address: 0x1234,
            },
            GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Ewram { local_address: 0x40 },
        )
    );

    memory_map
        .copy_direct_safe_bulk_value(surface, Arm7tdmiMemoryAccessWidth::Word, 2)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0200_0040, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1122_3344
    );
    assert_eq!(
        memory_map
            .load(0x0200_0044, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x5566_7788
    );
}

#[test]
fn direct_safe_bulk_copy_can_copy_common_case_rom_to_work_ram_without_allocation() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x1234..0x123C].copy_from_slice(&[0x44, 0x33, 0x22, 0x11, 0x88, 0x77, 0x66, 0x55]);
    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    let ewram_surface = memory_map
        .direct_safe_bulk_copy_surface(0x0800_1234, 0x0200_0040, Arm7tdmiMemoryAccessWidth::Word, 2)
        .unwrap();
    assert_eq!(
        memory_map
            .load_direct_safe_bulk_copy_last_word(ewram_surface, 8)
            .unwrap(),
        0x5566_7788
    );
    memory_map
        .copy_direct_safe_bulk_value_without_allocation(ewram_surface, Arm7tdmiMemoryAccessWidth::Word, 2)
        .unwrap();
    assert_eq!(
        memory_map
            .load(0x0200_0040, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1122_3344
    );
    assert_eq!(
        memory_map
            .load(0x0200_0044, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x5566_7788
    );

    let iwram_surface = memory_map
        .direct_safe_bulk_copy_surface(0x0800_1234, 0x0300_0040, Arm7tdmiMemoryAccessWidth::Word, 2)
        .unwrap();
    memory_map
        .copy_direct_safe_bulk_value_without_allocation(iwram_surface, Arm7tdmiMemoryAccessWidth::Word, 2)
        .unwrap();
    assert_eq!(
        memory_map
            .load(0x0300_0040, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1122_3344
    );
    assert_eq!(
        memory_map
            .load(0x0300_0044, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x5566_7788
    );
}

#[test]
fn direct_safe_bulk_copy_rejects_mirrored_wraps_and_partial_overlaps() {
    let memory_map = GbaMemoryMap::new().unwrap();

    assert_eq!(
        memory_map.direct_safe_bulk_copy_surface(0x0203_FFFC, 0x0300_0020, Arm7tdmiMemoryAccessWidth::Word, 2),
        None
    );
    assert_eq!(
        memory_map.direct_safe_bulk_copy_surface(0x0200_0010, 0x0200_0014, Arm7tdmiMemoryAccessWidth::Word, 3),
        None
    );
    assert!(
        memory_map
            .direct_safe_bulk_copy_surface(0x0200_0010, 0x0200_0010, Arm7tdmiMemoryAccessWidth::Word, 3)
            .is_some()
    );
}

#[test]
fn direct_safe_bulk_copy_rejects_rom_open_bus_and_hardware_fallback_ranges() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom_with_rtc_signature(0x0002_0000);
    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(
        memory_map.direct_safe_bulk_copy_surface(0x0801_FFFC, 0x0200_0040, Arm7tdmiMemoryAccessWidth::Word, 2),
        None
    );
    assert_eq!(
        memory_map.direct_safe_bulk_copy_surface(0x0800_00C4, 0x0200_0040, Arm7tdmiMemoryAccessWidth::Word, 1),
        None
    );
}

#[test]
fn aliases_addresses_with_high_bus_nibbles_back_into_the_gba_memory_map() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map.write_u8(0x1200_0001, 0x5A).unwrap();
    memory_map
        .store(0x1300_0002, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234)
        .unwrap();

    assert_eq!(memory_map.read_u8(0x0200_0001).unwrap(), 0x5A);
    assert_eq!(memory_map.read_u8(0x1200_0001).unwrap(), 0x5A);
    assert_eq!(
        memory_map
            .load(0x0300_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1234
    );
}

#[test]
fn applies_arm7tdmi_unaligned_word_load_rotation_rules() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    memory_map.write_u8(0x0200_0000, 0x44).unwrap();
    memory_map.write_u8(0x0200_0001, 0x33).unwrap();
    memory_map.write_u8(0x0200_0002, 0x22).unwrap();
    memory_map.write_u8(0x0200_0003, 0x11).unwrap();

    let loaded_value = memory_map
        .load(0x0200_0001, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    assert_eq!(loaded_value, 0x4411_2233);
}

#[test]
fn stores_halfwords_at_aligned_addresses_and_truncates_to_sixteen_bits() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0300_0003, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234_5678)
        .unwrap();

    assert_eq!(memory_map.read_u8(0x0300_0002).unwrap(), 0x78);
    assert_eq!(memory_map.read_u8(0x0300_0003).unwrap(), 0x56);
    assert_eq!(memory_map.read_u8(0x0300_0004).unwrap(), 0x00);
}

#[test]
fn routes_palette_ram_through_the_mirrored_window_and_repeats_byte_stores_across_halfwords() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map.write_u8(0x0500_0001, 0x5A).unwrap();
    memory_map
        .store(0x0500_0402, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0500_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x5A5A
    );
    assert_eq!(
        memory_map
            .load(0x0500_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1234
    );
    assert_eq!(memory_map.read_palette_entry(0).unwrap(), 0x5A5A);
    assert_eq!(memory_map.read_palette_entry(1).unwrap(), 0x1234);
}

#[test]
fn rejects_out_of_range_palette_entry_reads() {
    let memory_map = GbaMemoryMap::new().unwrap();

    let read_error = memory_map.read_palette_entry(512).unwrap_err();

    assert_eq!(read_error.message(), "gba palette entry index 512 is out of range; valid entries are 0..512");
}

#[test]
fn palette_entry_copy_helpers_read_contiguous_ranges() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let mut copied_entries = [0u16; 4];

    memory_map.write_palette_entry(4, 0x1111).unwrap();
    memory_map.write_palette_entry(5, 0x2222).unwrap();
    memory_map.write_palette_entry(6, 0x3333).unwrap();
    memory_map.write_palette_entry(7, 0x4444).unwrap();

    memory_map.copy_palette_entries(4, &mut copied_entries).unwrap();

    assert_eq!(copied_entries, [0x1111, 0x2222, 0x3333, 0x4444]);
}

#[test]
fn routes_vram_through_the_mirrored_window_and_applies_mode_sensitive_byte_store_rules() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234)
        .unwrap();
    memory_map.write_u8(0x0600_0001, 0x5A).unwrap();
    memory_map.write_u8(0x0601_0001, 0xA5).unwrap();
    memory_map
        .store(
            0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET),
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0083,
        )
        .unwrap();
    memory_map.write_u8(0x0601_2001, 0x77).unwrap();
    memory_map.write_u8(0x0601_4001, 0x66).unwrap();

    assert_eq!(
        memory_map
            .load(0x0601_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1234
    );
    assert_eq!(
        memory_map
            .load(0x0600_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x5A5A
    );
    assert_eq!(
        memory_map
            .load(0x0601_2000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x7777
    );
    assert_eq!(
        memory_map
            .load(0x0601_4000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0000
    );
}

#[test]
fn direct_vram_helpers_wrap_offsets_past_the_local_window() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .write_video_ram_halfword(0x0000_0000, 0xBEEF)
        .unwrap();

    assert_eq!(memory_map.read_video_ram_halfword(0x0002_0000).unwrap(), 0xBEEF);
}

#[test]
fn bitmap_modes_treat_the_first_half_of_the_upper_vram_mirror_as_inaccessible() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(
            0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET),
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0083,
        )
        .unwrap();
    memory_map
        .store(0x0601_0000, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234)
        .unwrap();
    memory_map
        .store(0x0601_4000, Arm7tdmiMemoryAccessWidth::Word, 0x5566_7788)
        .unwrap();
    memory_map
        .store(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)
        .unwrap();
    memory_map
        .store(0x0601_8004, Arm7tdmiMemoryAccessWidth::Word, 0xCAFE_BABE)
        .unwrap();
    memory_map
        .store(0x0601_C004, Arm7tdmiMemoryAccessWidth::Halfword, 0xA55A)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0000
    );
    assert_eq!(memory_map.read_u8(0x0601_8001).unwrap(), 0x00);
    assert_eq!(
        memory_map
            .load(0x0601_8004, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        memory_map
            .load(0x0601_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1234
    );
    assert_eq!(
        memory_map
            .load(0x0601_C000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x5566_7788
    );
    assert_eq!(
        memory_map
            .load(0x0601_4004, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0xA55A
    );
}

#[test]
fn video_ram_helper_accesses_support_the_upper_local_window_mirror() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .write_video_ram_halfword(0x0001_8800, 0x1234)
        .unwrap();

    assert_eq!(memory_map.read_video_ram_halfword(0x0001_8800).unwrap(), 0x1234);
    assert_eq!(memory_map.read_video_ram_halfword(0x0001_0800).unwrap(), 0x1234);
}

#[test]
fn video_ram_helper_reads_preserve_bitmap_mode_upper_mirror_zero_behavior() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0601_0800, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)
        .unwrap();
    memory_map
        .store(
            0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET),
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0003,
        )
        .unwrap();

    assert_eq!(memory_map.read_video_ram_halfword(0x0001_8800).unwrap(), 0x0000);
}

#[test]
fn routes_oam_through_the_mirrored_window_and_ignores_byte_stores() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map.write_u8(0x0700_0000, 0x7F).unwrap();
    memory_map
        .store(0x0700_0402, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0700_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0000
    );
    assert_eq!(
        memory_map
            .load(0x0700_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1234
    );
}

#[test]
fn exposes_explicit_object_attribute_halfword_helpers() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .write_object_attribute_halfword(0x0002, 0x1234)
        .unwrap();

    assert_eq!(memory_map.read_object_attribute_halfword(0x0002).unwrap(), 0x1234);
    assert_eq!(
        memory_map
            .load(0x0700_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1234
    );
}

#[test]
fn rejects_out_of_range_object_attribute_halfword_reads() {
    let memory_map = GbaMemoryMap::new().unwrap();

    let read_error = memory_map
        .read_object_attribute_halfword(GBA_OAM_BYTE_COUNT)
        .unwrap_err();

    assert_eq!(
        read_error.message(),
        "gba object attribute byte offset 0x00000400 is out of range; valid offsets are 0x00000000..0x000003FF"
    );
}

#[test]
fn joybus_receive_register_loads_clear_the_receive_status_bit() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOY_RECV_LO_OFFSET), 0x3344)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOY_RECV_HI_OFFSET), 0x1122)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET), 0x0002)?;
            Ok(())
        })
        .unwrap();

    let loaded_value = memory_map
        .load(0x0400_0000 + u32::from(GBA_IO_REGISTER_JOY_RECV_LO_OFFSET), Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    assert_eq!(loaded_value, 0x1122_3344);
    memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?, 0x0000);
            Ok(())
        })
        .unwrap();
}

#[test]
fn joybus_transmit_register_stores_raise_the_transfer_pending_status_bit() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET), 0x0030)?;
            Ok(())
        })
        .unwrap();

    memory_map
        .store(
            0x0400_0000 + u32::from(GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET),
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x1122,
        )
        .unwrap();

    memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET))?, 0x1122);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?, 0x0038);
            Ok(())
        })
        .unwrap();
}

#[test]
fn routes_game_pak_rom_reads_through_the_loaded_cartridge() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000_0000] = 0x44;
    rom_bytes[0x0000_0001] = 0x33;
    rom_bytes[0x0000_1234] = 0xAB;

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(memory_map.read_u8(0x0800_0000).unwrap(), 0x44);
    assert_eq!(memory_map.read_u8(0x0800_0001).unwrap(), 0x33);
    assert_eq!(memory_map.read_u8(0x0A00_1234).unwrap(), 0xAB);
    assert_eq!(memory_map.read_u8(0x0C00_1234).unwrap(), 0xAB);
}

#[test]
fn ignores_runtime_writes_to_the_game_pak_rom_window() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom(0x0002_0000);
    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    let expected_value = memory_map.read_u8(0x0800_0000).unwrap();

    memory_map.write_u8(0x0800_0000, 0x99).unwrap();

    assert_eq!(memory_map.read_u8(0x0800_0000).unwrap(), expected_value);
}

#[test]
fn exposes_open_bus_pattern_when_reading_past_the_visible_cartridge_size() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom(0x0002_0000);
    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(memory_map.read_u8(0x0804_3210).unwrap(), expected_open_bus_byte(0x0004_3210));
    assert_eq!(memory_map.read_u8(0x0A04_3211).unwrap(), expected_open_bus_byte(0x0004_3211));
}

#[test]
fn routes_the_game_pak_save_window_through_sram_backed_cartridges() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"SRAM_V");

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_map.write_u8(0x0E00_1234, 0x5A).unwrap();

    assert_eq!(memory_map.read_u8(0x0E00_1234).unwrap(), 0x5A);
    assert_eq!(memory_map.read_u8(0x0E00_9234).unwrap(), 0x5A);
}

#[test]
fn mirrors_the_game_pak_save_window_across_the_full_save_bus_region() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"SRAM_V");

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_map.write_u8(0x0E00_BEF4, 0xC3).unwrap();

    assert_eq!(memory_map.read_u8(0x0E00_BEF4).unwrap(), 0xC3);
    assert_eq!(memory_map.read_u8(0x0EEF_BEF4).unwrap(), 0xC3);
    assert_eq!(memory_map.read_u8(0x0FFF_BEF4).unwrap(), 0xC3);
}

#[test]
fn game_pak_save_accesses_follow_byte_wide_load_and_store_rules() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"SRAM_V");

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_map.write_u8(0x0E00_0100, 0xA5).unwrap();

    assert_eq!(
        memory_map
            .load(0x0E00_0100, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0xA5A5
    );
    assert_eq!(
        memory_map
            .load(0x0E00_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0xA5A5_A5A5
    );

    memory_map
        .store(0x0E00_0101, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234)
        .unwrap();
    memory_map
        .store(0x0E00_0102, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)
        .unwrap();

    assert_eq!(memory_map.read_u8(0x0E00_0101).unwrap(), 0x12);
    assert_eq!(memory_map.read_u8(0x0E00_0102).unwrap(), 0x22);
}

#[test]
fn direct_safe_save_window_loads_preserve_byte_wide_bus_rules() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"SRAM_V");

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_map.write_u8(0x0E00_1234, 0x5A).unwrap();

    let direct_safe_surface = memory_map
        .direct_safe_load_surface(0x0E00_1234, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();

    assert_eq!(
        direct_safe_surface,
        Some(GbaMemoryMapDirectSafeLoadSurface::GamePakSave {
            cartridge_local_address: 0x0200_1234,
        })
    );
    assert_eq!(
        memory_map
            .load_direct_safe_value(direct_safe_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x5A5A
    );
}

#[test]
fn direct_safe_video_memory_surfaces_match_mapped_palette_vram_and_oam_accesses() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    let palette_store_surface = memory_map
        .direct_safe_store_surface(0x0500_0001, Arm7tdmiMemoryAccessWidth::Byte)
        .unwrap();
    let vram_store_surface = memory_map
        .direct_safe_store_surface(0x0600_0002, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    let oam_store_surface = memory_map
        .direct_safe_store_surface(0x0700_0004, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    assert_eq!(palette_store_surface, GbaMemoryMapDirectSafeStoreSurface::Palette { address: 0x0500_0001 });
    assert_eq!(vram_store_surface, GbaMemoryMapDirectSafeStoreSurface::Vram { address: 0x0600_0002 });
    assert_eq!(oam_store_surface, GbaMemoryMapDirectSafeStoreSurface::Oam { address: 0x0700_0004 });

    memory_map
        .store_direct_safe_value(palette_store_surface, Arm7tdmiMemoryAccessWidth::Byte, 0x5A)
        .unwrap();
    memory_map
        .store_direct_safe_value(vram_store_surface, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234)
        .unwrap();
    memory_map
        .store_direct_safe_value(oam_store_surface, Arm7tdmiMemoryAccessWidth::Word, 0x89AB_CDEF)
        .unwrap();

    assert_eq!(
        memory_map
            .direct_safe_load_surface(0x0500_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Palette { local_address: 0 })
    );
    assert_eq!(
        memory_map
            .direct_safe_load_surface(0x0600_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Vram { address: 0x0600_0002 })
    );
    assert_eq!(
        memory_map
            .direct_safe_load_surface(0x0700_0004, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        Some(GbaMemoryMapDirectSafeLoadSurface::Oam { local_address: 4 })
    );
    assert_eq!(
        memory_map
            .load_direct_safe_value(
                GbaMemoryMapDirectSafeLoadSurface::Palette { local_address: 0 },
                Arm7tdmiMemoryAccessWidth::Halfword,
            )
            .unwrap(),
        0x5A5A
    );
    assert_eq!(
        memory_map
            .load_direct_safe_value(
                GbaMemoryMapDirectSafeLoadSurface::Vram { address: 0x0600_0002 },
                Arm7tdmiMemoryAccessWidth::Halfword,
            )
            .unwrap(),
        0x1234
    );
    assert_eq!(
        memory_map
            .load_direct_safe_value(GbaMemoryMapDirectSafeLoadSurface::Oam { local_address: 4 }, Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap(),
        0x89AB_CDEF
    );
}

#[test]
fn direct_safe_palette_word_access_wraps_last_halfword_to_palette_zero() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store_direct_safe_value(
            GbaMemoryMapDirectSafeStoreSurface::Palette { address: 0x0500_03FE },
            Arm7tdmiMemoryAccessWidth::Word,
            0xAABB_CCDD,
        )
        .unwrap();

    assert_eq!(memory_map.read_palette_entry(511).unwrap(), 0xCCDD);
    assert_eq!(memory_map.read_palette_entry(0).unwrap(), 0xAABB);
    assert_eq!(
        memory_map
            .load_direct_safe_value(
                GbaMemoryMapDirectSafeLoadSurface::Palette { local_address: 0x03FE },
                Arm7tdmiMemoryAccessWidth::Word,
            )
            .unwrap(),
        0xAABB_CCDD
    );
}

#[test]
fn direct_safe_vram_loads_preserve_bitmap_mode_zero_mirror_behavior() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)
        .unwrap();
    memory_map
        .store(
            0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET),
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0003,
        )
        .unwrap();

    let direct_safe_surface = memory_map
        .direct_safe_load_surface(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap()
        .unwrap();

    assert_eq!(direct_safe_surface, GbaMemoryMapDirectSafeLoadSurface::Vram { address: 0x0601_8000 });
    assert_eq!(
        memory_map
            .load_direct_safe_value(direct_safe_surface, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0
    );
}

#[test]
fn routes_rom2_ex_halfword_accesses_through_the_eeprom_protocol_instead_of_rom_write_protection() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"EEPROM_V");

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_map
        .store(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0001
    );
}

#[test]
fn direct_safe_eeprom_status_loads_cover_side_effect_free_busy_polls() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"EEPROM_V");

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_map
        .force_cartridge_eeprom_settle_remaining_cycles_for_testing(100)
        .unwrap();

    let busy_surface = memory_map
        .direct_safe_load_surface(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();

    assert_eq!(busy_surface, Some(GbaMemoryMapDirectSafeLoadSurface::GamePakEepromStatusHalfword));
    assert_eq!(
        memory_map
            .load_direct_safe_value(busy_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0
    );
}

#[test]
fn routes_game_pak_rom0_gpio_register_accesses_through_rtc_backed_cartridges() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom_with_rtc_signature(0x0002_0000);

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_map
        .store(0x0800_00C8, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)
        .unwrap();
    memory_map
        .store(0x0800_00C6, Arm7tdmiMemoryAccessWidth::Halfword, 0x0005)
        .unwrap();
    memory_map
        .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0005)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0800_00C8, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0001
    );
    assert_eq!(
        memory_map
            .load(0x0800_00C6, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0005
    );
    assert_eq!(
        memory_map
            .load(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0007
    );
}

#[test]
fn routes_game_pak_rom2_ex_and_save_window_accesses_through_e_reader_cartridges() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom(0x0002_0000);

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_map
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    memory_map.provision_cartridge_e_reader(true).unwrap();

    assert!(memory_map.cartridge_provisioned_e_reader().unwrap());
    assert_eq!(
        memory_map
            .load(0x0DF8_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0000
    );

    memory_map
        .store(0x0E00_FFB0, Arm7tdmiMemoryAccessWidth::Byte, 0x52)
        .unwrap();
    assert_eq!(
        memory_map
            .load(0x0E00_FFB0, Arm7tdmiMemoryAccessWidth::Byte)
            .unwrap(),
        0x52
    );
}

#[test]
fn routes_e_reader_scan_card_queueing_through_the_memory_map() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom(0x0002_0000);
    let mut scan_card_bytes = vec![0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 3];

    scan_card_bytes[0..2].copy_from_slice(&0x1200u16.to_le_bytes());
    scan_card_bytes[2..4].copy_from_slice(&0x1201u16.to_le_bytes());
    scan_card_bytes[GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT..GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 3].copy_from_slice(&[0x34, 0x12, 0x56]);

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_map
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    memory_map.provision_cartridge_e_reader(true).unwrap();
    memory_map
        .queue_cartridge_e_reader_scan_card_bytes(&scan_card_bytes)
        .unwrap();

    memory_map
        .store(0x0E00_FFB0, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        .unwrap();
    memory_map
        .store(0x0E00_FFB0, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0DFC_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1200
    );
    assert_eq!(
        memory_map
            .load(0x0DFC_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1201
    );

    memory_map
        .store(0x0E00_FFB1, Arm7tdmiMemoryAccessWidth::Byte, 0x00)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0DFC_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1234
    );
    assert_eq!(
        memory_map
            .load(0x0DFC_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0056
    );
}

#[test]
fn routes_game_pak_rom0_gpio_writes_into_rumble_state() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom(0x0002_0000);

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_map.provision_cartridge_rumble(true).unwrap();

    assert!(memory_map.cartridge_provisioned_rumble().unwrap());
    assert!(!memory_map.cartridge_rumble_active().unwrap());

    memory_map
        .store(0x0800_00C8, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)
        .unwrap();
    memory_map
        .store(0x0800_00C6, Arm7tdmiMemoryAccessWidth::Halfword, 0x0008)
        .unwrap();
    memory_map
        .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0008)
        .unwrap();

    assert!(memory_map.cartridge_rumble_active().unwrap());

    memory_map
        .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000)
        .unwrap();

    assert!(!memory_map.cartridge_rumble_active().unwrap());
}

#[test]
fn routes_game_pak_rom0_gpio_reads_through_gyro_sensor_cartridges() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom(0x0002_0000);

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_map.provision_cartridge_gyro_sensor(true).unwrap();
    memory_map.set_cartridge_gyro_sensor_sample(0x0ABC).unwrap();

    assert!(memory_map.cartridge_provisioned_gyro_sensor().unwrap());

    memory_map
        .store(0x0800_00C8, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)
        .unwrap();
    memory_map
        .store(0x0800_00C6, Arm7tdmiMemoryAccessWidth::Halfword, 0x0003)
        .unwrap();

    memory_map
        .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)
        .unwrap();
    let mut streamed_sample = (memory_map
        .load(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap()
        >> 2)
        << 15;

    for bit_index in (0..15).rev() {
        memory_map
            .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0002)
            .unwrap();
        memory_map
            .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000)
            .unwrap();
        streamed_sample |= (memory_map
            .load(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap()
            >> 2)
            << bit_index;
    }

    assert_eq!(streamed_sample, 0x0ABC);
}

#[test]
fn routes_game_pak_rom0_byte_accesses_through_tilt_sensor_cartridges() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom(0x0002_0000);

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_map.provision_cartridge_tilt_sensor(true).unwrap();
    memory_map
        .set_cartridge_tilt_sensor_sample_levels(0x0345, 0x0678)
        .unwrap();

    memory_map.write_u8(0x0800_8000, 0x55).unwrap();
    memory_map.write_u8(0x0800_8100, 0xAA).unwrap();

    assert_eq!(memory_map.read_u8(0x0800_8200).unwrap(), 0x45);
    assert_eq!(memory_map.read_u8(0x0800_8300).unwrap(), 0x83);
    assert_eq!(memory_map.read_u8(0x0800_8400).unwrap(), 0x78);
    assert_eq!(memory_map.read_u8(0x0800_8500).unwrap(), 0x06);
}

#[test]
fn detached_dma_memory_view_routes_rom2_ex_eeprom_streams_into_cartridge_storage() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom(0x0002_0000);
    let expected_block_bytes = [0xCA, 0xFE, 0xBA, 0xBE, 0x12, 0x34, 0x56, 0x78];

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    memory_map
        .with_io_register_bank_and_non_io_memory_mut(|_register_bank, memory| {
            write_dma_eeprom_block(memory, 0x0040, 10, expected_block_bytes)?;
            begin_dma_eeprom_read(memory, 0x0040, 10)?;

            let loaded_block_bytes = read_dma_eeprom_block(memory)?;

            assert_eq!(loaded_block_bytes, expected_block_bytes);
            assert_eq!(memory.load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)?, 0x0000);
            Ok(())
        })
        .unwrap();

    memory_map.advance_cartridge_cycles(115_000).unwrap();
    assert_eq!(
        memory_map
            .load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0001
    );
}

#[test]
fn detaches_the_io_register_bank_while_exposing_the_remaining_memory_map_for_dma() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0200_0000, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)
        .unwrap();

    memory_map
        .with_io_register_bank_and_non_io_memory_mut(|register_bank, memory| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), 0x1234)?;
            memory.store(0x0300_0000, Arm7tdmiMemoryAccessWidth::Word, 0x5566_7788)?;

            Ok(())
        })
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0300_0000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x5566_7788
    );
    assert_eq!(
        memory_map
            .load(0x0400_0000 + u32::from(GBA_IO_REGISTER_IE_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1234
    );
}

#[test]
fn detached_dma_memory_view_ignores_bios_and_unmapped_low_memory_stores() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];

    bios_bytes[0x0000..0x0004].copy_from_slice(&GBA_OFFICIAL_BIOS_CHECKSUM.to_le_bytes());
    memory_map.load_bios_bytes(&bios_bytes).unwrap();

    memory_map
        .with_io_register_bank_and_non_io_memory_mut(|_register_bank, memory| {
            memory.store(0x0000_0000, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)?;
            memory.store(0x0000_4000, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)?;
            Ok(())
        })
        .unwrap();

    assert_eq!(memory_map.read_u8(0x0000_0000).unwrap(), 0x7F);
    assert_eq!(memory_map.read_u8(0x0000_0001).unwrap(), 0x18);
    assert_eq!(
        memory_map
            .load(0x0000_4000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x0000_0000
    );
}

#[test]
fn detached_dma_memory_view_aliases_high_bus_nibbles_like_the_cpu_memory_map() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .with_io_register_bank_and_non_io_memory_mut(|_register_bank, memory| {
            memory.store(0x1200_0000, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)?;
            assert_eq!(memory.load(0x1200_0000, Arm7tdmiMemoryAccessWidth::Word)?, 0x1122_3344);
            Ok(())
        })
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0200_0000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1122_3344
    );
}

#[test]
fn detached_dma_memory_view_matches_bitmap_mode_vram_upper_mirror_rules() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(
            0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET),
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0083,
        )
        .unwrap();
    memory_map
        .store(0x0601_4000, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)
        .unwrap();

    memory_map
        .with_io_register_bank_and_non_io_memory_mut(|_register_bank, memory| {
            assert_eq!(memory.load(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword)?, 0x0000);
            assert_eq!(memory.load(0x0601_C000, Arm7tdmiMemoryAccessWidth::Word)?, 0x1122_3344);

            memory.store(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)?;
            memory.store(0x0601_C004, Arm7tdmiMemoryAccessWidth::Halfword, 0xA55A)?;

            Ok(())
        })
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0000
    );
    assert_eq!(
        memory_map
            .load(0x0601_4000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1122_3344
    );
    assert_eq!(
        memory_map
            .load(0x0601_4004, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0xA55A
    );
}

#[test]
fn detached_dma_memory_view_preserves_game_pak_save_byte_wide_access_rules() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    let rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"SRAM_V");

    memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    memory_map
        .with_io_register_bank_and_non_io_memory_mut(|_register_bank, memory| {
            memory.store(0x0E00_0203, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)?;
            assert_eq!(memory.load(0x0E00_0203, Arm7tdmiMemoryAccessWidth::Word)?, 0x1111_1111);

            Ok(())
        })
        .unwrap();

    assert_eq!(memory_map.read_u8(0x0E00_0203).unwrap(), 0x11);
}

#[test]
fn rejects_detached_io_accesses_from_the_dma_memory_view() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    let detached_io_access_error = memory_map
        .with_io_register_bank_and_non_io_memory_mut(|_register_bank, memory| {
            memory.load(0x0400_0000 + u32::from(GBA_IO_REGISTER_KEYINPUT_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
        })
        .unwrap_err();

    assert_eq!(
        detached_io_access_error.message(),
        "gba dma memory view cannot access detached IO address 0x04000130; device-aware MMIO dispatch is required"
    );
}
