use emulation_common_bus::BusDevice;

use super::test_support::{
    build_test_rom, enter_flash_command_mode, erase_flash_chip, erase_flash_sector, exit_flash_id_mode, program_flash_byte, switch_flash_bank,
};
use crate::{GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GbaCartridge};

#[test]
fn supports_flash_program_id_mode_and_bank_switching_sequences() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x0100..0x0107].copy_from_slice(b"FLASH_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    enter_flash_command_mode(&mut cartridge, 0x90);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0000)
            .unwrap(),
        0x32
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0001)
            .unwrap(),
        0x1B
    );
    exit_flash_id_mode(&mut cartridge);

    program_flash_byte(&mut cartridge, 0x0010, 0xA5);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0010)
            .unwrap(),
        0xA5
    );

    switch_flash_bank(&mut cartridge, 1);
    program_flash_byte(&mut cartridge, 0x0010, 0x3C);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0010)
            .unwrap(),
        0x3C
    );

    switch_flash_bank(&mut cartridge, 0);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0010)
            .unwrap(),
        0xA5
    );
}

#[test]
fn supports_flash_sector_and_chip_erase_sequences() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    program_flash_byte(&mut cartridge, 0x0123, 0x11);
    program_flash_byte(&mut cartridge, 0x2345, 0x22);

    erase_flash_sector(&mut cartridge, 0x2000);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0123)
            .unwrap(),
        0x11
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_2345)
            .unwrap(),
        0xFF
    );

    erase_flash_chip(&mut cartridge);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0123)
            .unwrap(),
        0xFF
    );
}
