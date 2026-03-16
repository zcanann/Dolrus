use emulation_common_bus::BusDevice;

use crate::gba_cartridge_gpio::{
    GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, GbaCartridgeGpio,
    build_rtc_command_byte, read_gpio_data_byte, read_gpio_low_byte, write_gpio_command_byte, write_gpio_data_byte, write_gpio_halfword,
};
use crate::{GBA_CARTRIDGE_HEADER_BYTE_COUNT, GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GbaCartridge, GbaCartridgeHeader, GbaCartridgeSaveType};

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
fn routes_sram_backed_save_window_accesses_through_the_cartridge() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_1234, 0x5A)
        .unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_1234)
            .unwrap(),
        0x5A
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_9234)
            .unwrap(),
        0x5A
    );
}

#[test]
fn leaves_eeprom_backed_save_window_reads_open_bus_like() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0000, 0x5A)
        .unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0000)
            .unwrap(),
        0xFF
    );
}

#[test]
fn supports_eeprom_command_stream_reads_and_writes() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    let expected_block_bytes = [0xDE, 0xAD, 0xBE, 0xEF, 0x11, 0x22, 0x33, 0x44];
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    write_eeprom_block(&mut cartridge, 0x0003, 6, expected_block_bytes);
    begin_eeprom_read(&mut cartridge, 0x0003, 6);

    assert_eq!(read_eeprom_block(&mut cartridge), expected_block_bytes);
    assert_eq!(cartridge.read_eeprom_halfword(), Some(0x0001));
}

#[test]
fn auto_initializes_and_grows_eeprom_storage_when_high_blocks_are_accessed_without_a_rom_signature() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let expected_block_bytes = [0xCA, 0xFE, 0xBA, 0xBE, 0x55, 0xAA, 0x12, 0x34];

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    write_eeprom_block(&mut cartridge, 0x0040, 10, expected_block_bytes);
    begin_eeprom_read(&mut cartridge, 0x0040, 10);

    assert_eq!(read_eeprom_block(&mut cartridge), expected_block_bytes);
}

#[test]
fn detects_rtc_gpio_support_from_known_game_codes_without_a_rom_signature() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom_with_game_code(0x0020_0000, *b"AXVE");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(cartridge.detected_save_type(), Some(GbaCartridgeSaveType::Flash1M));

    program_flash_byte(&mut cartridge, 0x0010, 0xA5);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0010)
            .unwrap(),
        0xA5
    );
}

#[test]
fn detects_rumble_gpio_support_from_known_game_codes_without_a_rom_signature() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom_with_game_code(0x0020_0000, *b"V49E");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(cartridge.detected_save_type(), Some(GbaCartridgeSaveType::Sram));

    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_1234, 0x5A)
        .unwrap();
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_1234)
            .unwrap(),
        0x5A
    );
}

#[test]
fn detects_mixed_rumble_and_gyro_gpio_support_from_warioware_game_codes_without_a_rom_signature() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom_with_game_code(0x0020_0000, *b"RZWE");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(cartridge.detected_save_type(), Some(GbaCartridgeSaveType::Sram));
}

#[test]
fn detects_tilt_save_window_support_from_known_game_codes_without_a_rom_signature() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom_with_game_code(0x0020_0000, *b"KYGE");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    assert_eq!(cartridge.detected_save_type(), Some(GbaCartridgeSaveType::Eeprom));
    latch_tilt_sensor_samples(&mut cartridge);

    assert_tilt_sensor_samples(&cartridge, 0x03A0, 0x03A0);
}

#[test]
fn exposes_gpio_registers_only_after_the_control_register_enables_readback() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS)
            .unwrap(),
        0x00
    );

    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x01)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, 0x05)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x05)
        .unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS)
            .unwrap(),
        0x01
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS)
            .unwrap(),
        0x05
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS)
            .unwrap(),
        0x07
    );
}

#[test]
fn supports_rtc_control_register_command_reads_and_writes_through_gpio() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let gpio = cartridge.gpio_mut_for_testing().unwrap();
    write_gpio_command_byte(gpio, build_rtc_command_byte(4, false));
    write_gpio_data_byte(gpio, 0x00);
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0000);

    write_gpio_command_byte(gpio, build_rtc_command_byte(4, true));
    assert_eq!(read_gpio_data_byte(gpio), 0x00);

    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x0001);
    assert_eq!(read_gpio_low_byte(gpio, GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS), 0x01);
}

#[test]
fn supports_rtc_datetime_reads_through_gpio() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let gpio = cartridge.gpio_mut_for_testing().unwrap();
    write_gpio_command_byte(gpio, build_rtc_command_byte(2, true));

    assert_eq!(read_gpio_data_byte(gpio), 0x00);
    assert_eq!(read_gpio_data_byte(gpio), 0x01);
    assert_eq!(read_gpio_data_byte(gpio), 0x01);
    assert_eq!(read_gpio_data_byte(gpio), 0x06);
    assert_eq!(read_gpio_data_byte(gpio), 0x00);
    assert_eq!(read_gpio_data_byte(gpio), 0x00);
    assert_eq!(read_gpio_data_byte(gpio), 0x00);
}

#[test]
fn supports_rtc_datetime_reads_for_boktai_game_code_detection() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom_with_game_code(0x0020_0000, *b"U3IE");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    assert_eq!(cartridge.detected_save_type(), Some(GbaCartridgeSaveType::Eeprom));

    let gpio = cartridge.gpio_mut_for_testing().unwrap();
    write_gpio_command_byte(gpio, build_rtc_command_byte(2, true));

    assert_eq!(read_gpio_data_byte(gpio), 0x00);
    assert_eq!(read_gpio_data_byte(gpio), 0x01);
    assert_eq!(read_gpio_data_byte(gpio), 0x01);
    assert_eq!(read_gpio_data_byte(gpio), 0x06);
    assert_eq!(read_gpio_data_byte(gpio), 0x00);
    assert_eq!(read_gpio_data_byte(gpio), 0x00);
    assert_eq!(read_gpio_data_byte(gpio), 0x00);
}

#[test]
fn latches_light_sensor_samples_and_raises_gpio_pin_three_after_enough_clock_edges() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom_with_game_code(0x0020_0000, *b"U3IE");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert!(
        cartridge
            .gpio_mut_for_testing()
            .unwrap()
            .set_light_sample_for_testing(3)
    );

    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x01)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, 0x07)
        .unwrap();

    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x02)
        .unwrap();
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS)
            .unwrap(),
        0x02
    );

    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x00)
        .unwrap();
    pulse_light_sensor_clock(&mut cartridge);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS)
            .unwrap(),
        0x00
    );

    pulse_light_sensor_clock(&mut cartridge);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS)
            .unwrap(),
        0x00
    );

    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x01)
        .unwrap();
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS)
            .unwrap(),
        0x09
    );
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x00)
        .unwrap();
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS)
            .unwrap(),
        0x08
    );
}

#[test]
fn tracks_rumble_motor_state_from_gpio_pin_three_for_rumble_cartridges() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom_with_game_code(0x0020_0000, *b"V49E");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let gpio = cartridge.gpio_mut_for_testing().unwrap();
    assert!(!gpio.rumble_motor_enabled_for_testing());

    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x0001);
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, 0x0008);
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0008);

    assert_eq!(read_gpio_low_byte(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS), 0x08);
    assert!(gpio.rumble_motor_enabled_for_testing());

    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0000);

    assert_eq!(read_gpio_low_byte(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS), 0x00);
    assert!(!gpio.rumble_motor_enabled_for_testing());
}

#[test]
fn streams_gyro_bits_from_gpio_pin_two_while_tracking_rumble_pin_three_for_warioware_cartridges() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom_with_game_code(0x0020_0000, *b"RZWE");
    let expected_sample = 0xA5C3;

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let gpio = cartridge.gpio_mut_for_testing().unwrap();
    assert!(gpio.set_gyro_sample_for_testing(expected_sample));
    assert!(!gpio.rumble_motor_enabled_for_testing());

    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x0001);
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, 0x000B);

    assert_eq!(read_gyro_sample_through_gpio(gpio), expected_sample);
    assert!(gpio.rumble_motor_enabled_for_testing());

    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0000);
    assert!(!gpio.rumble_motor_enabled_for_testing());
}

#[test]
fn latches_tilt_sensor_samples_through_save_window_registers_for_koro_koro_cartridges() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom_with_game_code(0x0020_0000, *b"KHPJ");
    let expected_sample_x = 0x0456;
    let expected_sample_y = 0x0123;

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    assert!(cartridge.set_tilt_samples_for_testing(expected_sample_x, expected_sample_y));

    assert_tilt_sensor_samples(&cartridge, 0x03A0, 0x03A0);

    latch_tilt_sensor_samples(&mut cartridge);

    assert_tilt_sensor_samples(&cartridge, expected_sample_x, expected_sample_y);
}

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

#[test]
fn rejects_roms_that_do_not_reach_the_header() {
    let mut cartridge = GbaCartridge::new();

    let load_error = cartridge
        .load_rom_bytes(&vec![0x00; GBA_CARTRIDGE_HEADER_BYTE_COUNT - 1])
        .unwrap_err();

    assert_eq!(load_error.message(), "gba cartridge header requires at least 192 bytes but received 191");
}

fn build_test_rom(rom_byte_count: usize) -> Vec<u8> {
    build_test_rom_with_game_code(rom_byte_count, *b"ABCE")
}

fn build_test_rom_with_game_code(
    rom_byte_count: usize,
    game_code: [u8; 4],
) -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(&game_code);
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = GbaCartridgeHeader::compute_checksum_from_rom_bytes(&rom_bytes).unwrap();

    rom_bytes
}

fn build_test_rtc_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = build_test_rom(rom_byte_count);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"SIIRTC_V");

    rom_bytes
}

fn expected_open_bus_byte(local_address: u32) -> u8 {
    (((local_address >> 1) >> ((local_address & 0x1) * 8)) & 0xFF) as u8
}

fn pulse_light_sensor_clock(cartridge: &mut GbaCartridge) {
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x01)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x00)
        .unwrap();
}

fn latch_tilt_sensor_samples(cartridge: &mut GbaCartridge) {
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_8000, 0x55)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_8100, 0xAA)
        .unwrap();
}

fn assert_tilt_sensor_samples(
    cartridge: &GbaCartridge,
    expected_sample_x: u16,
    expected_sample_y: u16,
) {
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_8200)
            .unwrap(),
        (expected_sample_x & 0x00FF) as u8
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_8300)
            .unwrap(),
        (((expected_sample_x >> 8) & 0x0F) as u8) | 0x80
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_8400)
            .unwrap(),
        (expected_sample_y & 0x00FF) as u8
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_8500)
            .unwrap(),
        ((expected_sample_y >> 8) & 0x0F) as u8
    );
}

fn read_gyro_sample_through_gpio(gpio: &mut GbaCartridgeGpio) -> u16 {
    let mut assembled_sample = 0u16;

    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0009);
    assembled_sample |= u16::from((read_gpio_low_byte(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS) >> 2) & 0x1) << 15;

    for bit_index in (0..15).rev() {
        write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x000A);
        write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0008);
        assembled_sample |= u16::from((read_gpio_low_byte(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS) >> 2) & 0x1) << bit_index;
    }

    assembled_sample
}

fn begin_eeprom_read(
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

fn read_eeprom_block(cartridge: &mut GbaCartridge) -> [u8; 8] {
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

fn write_eeprom_block(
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

fn write_eeprom_bit(
    cartridge: &mut GbaCartridge,
    bit: u16,
    remaining_transfer_unit_count: u32,
) {
    assert!(cartridge.write_eeprom_halfword(bit, remaining_transfer_unit_count));
}

fn enter_flash_command_mode(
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

fn exit_flash_id_mode(cartridge: &mut GbaCartridge) {
    enter_flash_command_mode(cartridge, 0xF0);
}

fn program_flash_byte(
    cartridge: &mut GbaCartridge,
    address_in_bank: u32,
    value: u8,
) {
    enter_flash_command_mode(cartridge, 0xA0);
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + address_in_bank, value)
        .unwrap();
}

fn switch_flash_bank(
    cartridge: &mut GbaCartridge,
    bank_index: u8,
) {
    enter_flash_command_mode(cartridge, 0xB0);
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32, bank_index)
        .unwrap();
}

fn erase_flash_sector(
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

fn erase_flash_chip(cartridge: &mut GbaCartridge) {
    enter_flash_command_mode(cartridge, 0x80);
    enter_flash_command_mode(cartridge, 0x10);
}
