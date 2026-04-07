use emulation_common_bus::BusDevice;

use crate::gba_cartridge_gpio::{GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, read_gpio_low_byte, write_gpio_halfword};
use crate::{
    GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT, GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT, GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GbaCartridge,
    GbaCartridgeHeader,
};

pub(super) const GBA_RTC_SECOND_CYCLE_COUNT: u32 = 16_777_216;

pub(super) fn build_test_rom(rom_byte_count: usize) -> Vec<u8> {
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

pub(super) fn build_test_rtc_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = build_test_rom(rom_byte_count);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"SIIRTC_V");

    rom_bytes
}

pub(super) fn build_test_persistent_rtc_save_bytes(
    save_byte_count: usize,
    control: u8,
    time_bytes: [u8; 7],
    subsecond_cycle_remainder: u32,
) -> Vec<u8> {
    let mut persistent_save_bytes = vec![0xFF; save_byte_count];
    persistent_save_bytes.extend_from_slice(&time_bytes);
    persistent_save_bytes.push(control);
    persistent_save_bytes.extend_from_slice(&u64::from(subsecond_cycle_remainder).to_le_bytes());
    persistent_save_bytes
}

pub(super) fn expected_open_bus_byte(local_address: u32) -> u8 {
    (((local_address >> 1) >> ((local_address & 0x1) * 8)) & 0xFF) as u8
}

pub(super) fn begin_eeprom_read(
    cartridge: &mut GbaCartridge,
    block_index: u16,
    address_bit_count: u32,
) {
    let mut remaining_transfer_unit_count = 2 + address_bit_count + 1;

    write_eeprom_bit(cartridge, 1, remaining_transfer_unit_count);
    remaining_transfer_unit_count -= 1;
    write_eeprom_bit(cartridge, 1, remaining_transfer_unit_count);
    remaining_transfer_unit_count -= 1;

    for address_bit_index in (0..address_bit_count).rev() {
        let address_bit = (u32::from(block_index) >> address_bit_index) & 0x1;
        write_eeprom_bit(cartridge, address_bit as u16, remaining_transfer_unit_count);
        remaining_transfer_unit_count -= 1;
    }

    write_eeprom_bit(cartridge, 0, remaining_transfer_unit_count);
}

pub(super) fn read_eeprom_block(cartridge: &mut GbaCartridge) -> [u8; 8] {
    for _padding_bit_index in 0..4 {
        assert_eq!(cartridge.read_eeprom_halfword(), Some(0x0000));
    }

    let mut block_bytes = [0; 8];
    for block_byte in &mut block_bytes {
        let mut assembled_byte = 0u8;
        for _bit_index in 0..8 {
            assembled_byte <<= 1;
            assembled_byte |= (cartridge.read_eeprom_halfword().unwrap() & 0x1) as u8;
        }

        *block_byte = assembled_byte;
    }

    block_bytes
}

pub(super) fn write_eeprom_block(
    cartridge: &mut GbaCartridge,
    block_index: u16,
    address_bit_count: u32,
    block_bytes: [u8; 8],
) {
    let mut remaining_transfer_unit_count = 2 + address_bit_count + 64 + 1;

    write_eeprom_bit(cartridge, 1, remaining_transfer_unit_count);
    remaining_transfer_unit_count -= 1;
    write_eeprom_bit(cartridge, 0, remaining_transfer_unit_count);
    remaining_transfer_unit_count -= 1;

    for address_bit_index in (0..address_bit_count).rev() {
        let address_bit = (u32::from(block_index) >> address_bit_index) & 0x1;
        write_eeprom_bit(cartridge, address_bit as u16, remaining_transfer_unit_count);
        remaining_transfer_unit_count -= 1;
    }

    for block_byte in block_bytes {
        for bit_index in (0..8).rev() {
            let data_bit = (block_byte >> bit_index) & 0x1;
            write_eeprom_bit(cartridge, u16::from(data_bit), remaining_transfer_unit_count);
            remaining_transfer_unit_count -= 1;
        }
    }

    write_eeprom_bit(cartridge, 0, remaining_transfer_unit_count);
}

pub(super) fn enter_flash_command_mode(
    cartridge: &mut GbaCartridge,
    command: u8,
) {
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x5555, 0xAA)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x2AAA, 0x55)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x5555, command)
        .unwrap();
}

pub(super) fn exit_flash_id_mode(cartridge: &mut GbaCartridge) {
    enter_flash_command_mode(cartridge, 0xF0);
}

pub(super) fn program_flash_byte(
    cartridge: &mut GbaCartridge,
    address_in_bank: u32,
    value: u8,
) {
    enter_flash_command_mode(cartridge, 0xA0);
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + address_in_bank, value)
        .unwrap();
}

pub(super) fn switch_flash_bank(
    cartridge: &mut GbaCartridge,
    bank_index: u8,
) {
    enter_flash_command_mode(cartridge, 0xB0);
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32, bank_index)
        .unwrap();
}

pub(super) fn erase_flash_sector(
    cartridge: &mut GbaCartridge,
    sector_start_address: u32,
) {
    enter_flash_command_mode(cartridge, 0x80);
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x5555, 0xAA)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x2AAA, 0x55)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + sector_start_address, 0x30)
        .unwrap();
}

pub(super) fn erase_flash_chip(cartridge: &mut GbaCartridge) {
    enter_flash_command_mode(cartridge, 0x80);
    enter_flash_command_mode(cartridge, 0x10);
}

pub(super) fn e_reader_begin_serial_session(cartridge: &mut GbaCartridge) {
    write_e_reader_control0(cartridge, 0x03);
    write_e_reader_control0(cartridge, 0x02);
    write_e_reader_control0(cartridge, 0x00);
}

pub(super) fn e_reader_end_serial_session(cartridge: &mut GbaCartridge) {
    write_e_reader_control0(cartridge, 0x06);
    write_e_reader_control0(cartridge, 0x07);
}

pub(super) fn reset_e_reader(cartridge: &mut GbaCartridge) {
    cartridge.write_u8(0x00FA_0000, 0x02).unwrap();
}

pub(super) fn advance_e_reader_scanline(cartridge: &mut GbaCartridge) {
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1, 0x00)
        .unwrap();
}

pub(super) fn assert_e_reader_data_words(
    cartridge: &GbaCartridge,
    expected_words: &[u16; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT],
) {
    for (word_index, expected_word) in expected_words.iter().enumerate() {
        let data_word_address = 0x00FC_0000 + (word_index as u32 * 2);
        let low_byte = cartridge.read_u8(data_word_address).unwrap();
        let high_byte = cartridge.read_u8(data_word_address + 1).unwrap();

        assert_eq!(u16::from_le_bytes([low_byte, high_byte]), *expected_word);
    }
}

pub(super) fn build_e_reader_scanline_block(seed: u16) -> [u16; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT] {
    let mut words = [0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT];
    for (word_index, word) in words.iter_mut().enumerate() {
        *word = seed.wrapping_add(word_index as u16);
    }

    words
}

pub(super) fn build_e_reader_scan_card_bytes_from_blocks(scanline_blocks: &[[u16; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT]]) -> Vec<u8> {
    let mut scan_card_bytes = Vec::with_capacity(scanline_blocks.len() * GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT);

    for scanline_block in scanline_blocks {
        for word in scanline_block {
            scan_card_bytes.extend_from_slice(&word.to_le_bytes());
        }
    }

    scan_card_bytes
}

pub(super) fn read_e_reader_data_word(
    cartridge: &GbaCartridge,
    word_index: usize,
) -> u16 {
    let data_word_address = 0x00FC_0000 + (word_index as u32 * 2);
    let low_byte = cartridge.read_u8(data_word_address).unwrap();
    let high_byte = cartridge.read_u8(data_word_address + 1).unwrap();

    u16::from_le_bytes([low_byte, high_byte])
}

pub(super) fn set_e_reader_scan_enabled(
    cartridge: &mut GbaCartridge,
    scan_enabled: bool,
) {
    let control_value = if scan_enabled { 0x18 } else { 0x08 };
    write_e_reader_control0(cartridge, control_value);
    if scan_enabled {
        write_e_reader_control0(cartridge, control_value);
    }
}

pub(super) fn set_e_reader_scan_height(
    cartridge: &mut GbaCartridge,
    configured_scan_height: u16,
) {
    let [scan_height_low, scan_height_high] = configured_scan_height.to_le_bytes();

    e_reader_begin_serial_session(cartridge);
    e_reader_write_serial_byte(cartridge, 0x22);
    e_reader_write_serial_byte(cartridge, 0x14);
    e_reader_write_serial_byte(cartridge, scan_height_high);
    e_reader_write_serial_byte(cartridge, scan_height_low);
}

pub(super) fn e_reader_select_serial_register(
    cartridge: &mut GbaCartridge,
    register_index: u8,
) {
    e_reader_begin_serial_session(cartridge);
    e_reader_write_serial_byte(cartridge, 0x22);
    e_reader_write_serial_byte(cartridge, register_index);
    e_reader_end_serial_session(cartridge);
}

pub(super) fn e_reader_write_serial_byte(
    cartridge: &mut GbaCartridge,
    value: u8,
) {
    e_reader_write_serial_bits(cartridge, value, 8);
}

pub(super) fn e_reader_write_serial_bits(
    cartridge: &mut GbaCartridge,
    value: u8,
    bit_count: u8,
) {
    for bit_index in (8 - bit_count..8).rev() {
        let data_bit = (value >> bit_index) & 0x1;
        let high_control = 0x06 | data_bit;
        let low_control = 0x04 | data_bit;
        write_e_reader_control0(cartridge, high_control);
        write_e_reader_control0(cartridge, low_control);
    }
}

pub(super) fn e_reader_read_serial_byte(cartridge: &mut GbaCartridge) -> u8 {
    e_reader_read_serial_bits(cartridge, 8)
}

pub(super) fn e_reader_read_serial_bits(
    cartridge: &mut GbaCartridge,
    bit_count: u8,
) -> u8 {
    let mut value = 0u8;
    for _bit_index in 0..bit_count {
        write_e_reader_control0(cartridge, 0x02);
        write_e_reader_control0(cartridge, 0x00);
        value <<= 1;
        value |= cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0)
            .unwrap()
            & 0x1;
    }

    value
}

pub(super) fn write_e_reader_control0(
    cartridge: &mut GbaCartridge,
    control_value: u8,
) {
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0, control_value)
        .unwrap();
}

pub(super) fn write_e_reader_control1(
    cartridge: &mut GbaCartridge,
    control_value: u8,
) {
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1, control_value)
        .unwrap();
}

pub(super) fn clock_light_sensor_once(gpio: &mut crate::gba_cartridge_gpio::GbaCartridgeGpio) -> u8 {
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0000);
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0001);
    read_gpio_low_byte(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS)
}

pub(super) fn read_gyro_sample(gpio: &mut crate::gba_cartridge_gpio::GbaCartridgeGpio) -> u16 {
    let mut streamed_sample = 0u16;

    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0001);
    streamed_sample |= u16::from((read_gpio_low_byte(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS) >> 2) & 0x1) << 15;

    for bit_index in (0..15).rev() {
        write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0002);
        write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0000);
        streamed_sample |= u16::from((read_gpio_low_byte(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS) >> 2) & 0x1) << bit_index;
    }

    streamed_sample
}

fn write_eeprom_bit(
    cartridge: &mut GbaCartridge,
    bit: u16,
    remaining_transfer_unit_count: u32,
) {
    assert!(cartridge.write_eeprom_halfword(bit, remaining_transfer_unit_count));
}
