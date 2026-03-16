use emulation_common_bus::BusDevice;

use crate::{GBA_CARTRIDGE_HEADER_BYTE_COUNT, GbaCartridge, GbaCartridgeHeader, GbaCartridgeSaveType};

#[test]
fn loads_header_fields_from_rom_bytes() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    let header = cartridge.header().unwrap();

    assert_eq!(header.entry_instruction(), 0xEA00_0000);
    assert_eq!(header.game_title_text(), "TEST GAME");
    assert_eq!(header.game_code_text(), "ABCE");
    assert_eq!(header.maker_code_text(), "01");
    assert_eq!(header.fixed_value(), 0x96);
    assert_eq!(header.software_version(), 3);
    assert!(header.has_valid_complement_check());
}

#[test]
fn reports_invalid_header_complement_checks_without_rejecting_the_rom() {
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x00BD] ^= 0x5A;

    let header = GbaCartridgeHeader::from_rom_bytes(&rom_bytes).unwrap();

    assert!(!header.has_valid_complement_check());
}

#[test]
fn mirrors_one_mebibyte_roms_four_times() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0010_0000);
    rom_bytes[0x0001_2345] = 0x6C;
    rom_bytes[0x000F_FFFE] = 0xA7;

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(cartridge.pristine_rom_byte_count(), 0x0010_0000);
    assert_eq!(cartridge.visible_rom_byte_count(), 0x0040_0000);
    assert_eq!(cartridge.read_rom_u8(0x0001_2345).unwrap(), 0x6C);
    assert_eq!(cartridge.read_rom_u8(0x0011_2345).unwrap(), 0x6C);
    assert_eq!(cartridge.read_rom_u8(0x002F_FFFE).unwrap(), 0xA7);
    assert_eq!(cartridge.read_rom_u8(0x003F_FFFE).unwrap(), 0xA7);
}

#[test]
fn detects_standard_save_type_signatures_from_rom_bytes() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0002_0000);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(cartridge.detected_save_type(), Some(GbaCartridgeSaveType::Eeprom));
}

#[test]
fn prefers_flash1m_over_generic_flash_signatures_when_both_are_present() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0002_0000);
    rom_bytes[0x0100..0x0107].copy_from_slice(b"FLASH_V");
    rom_bytes[0x0120..0x0129].copy_from_slice(b"FLASH1M_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(cartridge.detected_save_type(), Some(GbaCartridgeSaveType::Flash1M));
}

#[test]
fn leaves_save_type_undetected_when_no_standard_signature_is_present() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0002_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(cartridge.detected_save_type(), None);
}

#[test]
fn returns_open_bus_bytes_past_the_loaded_rom_size() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0002_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(cartridge.read_rom_u8(0x0004_3210).unwrap(), expected_open_bus_byte(0x0004_3210));
    assert_eq!(cartridge.read_rom_u8(0x0004_3211).unwrap(), expected_open_bus_byte(0x0004_3211));
}

#[test]
fn rejects_runtime_writes_to_the_rom_window() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let write_error = cartridge.write_u8(0x0000_0100, 0xAA).unwrap_err();

    assert_eq!(write_error.message(), "gba cartridge ROM is read-only at local address 0x00000100");
}

#[test]
fn rejects_roms_that_do_not_reach_the_header() {
    let mut cartridge = GbaCartridge::new();

    let load_error = cartridge
        .load_rom_bytes(&vec![0x00; GBA_CARTRIDGE_HEADER_BYTE_COUNT - 1])
        .unwrap_err();

    assert_eq!(load_error.message(), "gba cartridge header requires at least 192 bytes but received 191");
}

fn build_test_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = GbaCartridgeHeader::compute_checksum_from_rom_bytes(&rom_bytes).unwrap();

    rom_bytes
}

fn expected_open_bus_byte(local_address: u32) -> u8 {
    (((local_address >> 1) >> ((local_address & 0x1) * 8)) & 0xFF) as u8
}
