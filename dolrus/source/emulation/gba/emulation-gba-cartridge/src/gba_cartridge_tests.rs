use emulation_common_bus::BusDevice;

use crate::gba_cartridge_e_reader::GbaCartridgeEReader;
use crate::gba_cartridge_gpio::{
    GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, build_rtc_command_byte,
    read_gpio_data_byte, read_gpio_low_byte, write_gpio_command_byte, write_gpio_data_byte, write_gpio_halfword,
};
use crate::gba_cartridge_tilt_sensor::{
    GBA_CARTRIDGE_TILT_SENSOR_SAMPLE_LOCAL_ADDRESS, GBA_CARTRIDGE_TILT_SENSOR_WRITE_ENABLE_LOCAL_ADDRESS, GBA_CARTRIDGE_TILT_SENSOR_X_HIGH_LOCAL_ADDRESS,
    GBA_CARTRIDGE_TILT_SENSOR_X_LOW_LOCAL_ADDRESS, GBA_CARTRIDGE_TILT_SENSOR_Y_HIGH_LOCAL_ADDRESS, GBA_CARTRIDGE_TILT_SENSOR_Y_LOW_LOCAL_ADDRESS,
};
use crate::{
    GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT, GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT, GBA_CARTRIDGE_HEADER_BYTE_COUNT,
    GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GbaCartridge, GbaCartridgeHeader, GbaCartridgeSaveType,
};

const GBA_RTC_SECOND_CYCLE_COUNT: u32 = 16_777_216;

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
fn detects_rtc_gpio_signatures_from_rom_bytes() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0002_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert!(cartridge.detected_rtc_gpio());
    assert!(cartridge.provisioned_rtc_gpio());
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
fn loads_sram_save_bytes_after_the_rom_and_exports_them_unchanged() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    let mut save_bytes = vec![0xFF; 0x0000_8000];
    rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
    save_bytes[0x1234] = 0x5A;
    save_bytes[0x7FFF] = 0xC3;

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.load_save_bytes(&save_bytes).unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_1234)
            .unwrap(),
        0x5A
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFFF)
            .unwrap(),
        0xC3
    );
    assert_eq!(cartridge.save_bytes(), Some(save_bytes));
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
fn infers_eeprom_save_storage_from_explicit_save_bytes_when_the_rom_has_no_signature() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let mut save_bytes = vec![0xFF; 0x0000_0200];
    save_bytes[0x0000..0x0008].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF, 0x11, 0x22, 0x33, 0x44]);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.load_save_bytes(&save_bytes).unwrap();
    begin_eeprom_read(&mut cartridge, 0x0000, 6);

    assert_eq!(read_eeprom_block(&mut cartridge), [0xDE, 0xAD, 0xBE, 0xEF, 0x11, 0x22, 0x33, 0x44]);
    assert_eq!(cartridge.save_bytes(), Some(save_bytes));
}

#[test]
fn rejects_save_bytes_before_any_rom_is_loaded() {
    let mut cartridge = GbaCartridge::new();

    let load_error = cartridge.load_save_bytes(&vec![0xFF; 0x0000_8000]).unwrap_err();

    assert_eq!(load_error.message(), "gba cartridge save bytes require cartridge ROM bytes to be loaded first");
}

#[test]
fn can_provision_a_save_type_for_signatureless_roms() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Eeprom))
        .unwrap();

    assert_eq!(cartridge.detected_save_type(), None);
    assert_eq!(cartridge.provisioned_save_type(), Some(GbaCartridgeSaveType::Eeprom));
}

#[test]
fn can_force_no_save_device_even_when_the_rom_signature_detects_one() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_save_type(None).unwrap();

    assert_eq!(cartridge.detected_save_type(), Some(GbaCartridgeSaveType::Sram));
    assert_eq!(cartridge.provisioned_save_type(), None);
    assert_eq!(cartridge.save_bytes(), None);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_1234)
            .unwrap(),
        0xFF
    );
}

#[test]
fn can_provision_rtc_backed_gpio_for_signatureless_roms() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_rtc_backed_gpio(true).unwrap();

    assert!(!cartridge.detected_rtc_gpio());
    assert!(cartridge.provisioned_rtc_gpio());
}

#[test]
fn can_provision_light_sensor_gpio_for_signatureless_roms() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_light_sensor(true).unwrap();

    assert!(!cartridge.detected_rtc_gpio());
    assert!(!cartridge.provisioned_rtc_gpio());
    assert!(cartridge.provisioned_light_sensor());
}

#[test]
fn can_provision_gyro_sensor_for_signatureless_roms() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_gyro_sensor(true).unwrap();

    assert!(cartridge.provisioned_gyro_sensor());
}

#[test]
fn can_add_light_sensor_support_without_removing_provisioned_rtc_gpio() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_light_sensor(true).unwrap();

    assert!(cartridge.provisioned_rtc_gpio());
    assert!(cartridge.provisioned_light_sensor());
}

#[test]
fn can_provision_rumble_for_signatureless_roms() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_rumble(true).unwrap();

    assert!(cartridge.provisioned_rumble());
    assert!(!cartridge.rumble_active());
}

#[test]
fn can_provision_tilt_sensor_for_signatureless_roms() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_tilt_sensor(true).unwrap();

    assert!(cartridge.provisioned_tilt_sensor());
}

#[test]
fn can_force_rtc_backed_gpio_off_even_when_the_rom_signature_detects_one() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_rtc_backed_gpio(false).unwrap();

    assert!(cartridge.detected_rtc_gpio());
    assert!(!cartridge.provisioned_rtc_gpio());

    let write_error = cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x01)
        .unwrap_err();

    assert_eq!(write_error.message(), "gba cartridge ROM is read-only at local address 0x000000C8");
}

#[test]
fn rejects_save_type_provisioning_before_any_rom_is_loaded() {
    let mut cartridge = GbaCartridge::new();

    let provision_error = cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Sram))
        .unwrap_err();

    assert_eq!(
        provision_error.message(),
        "gba cartridge save-type provisioning requires cartridge ROM bytes to be loaded first"
    );
}

#[test]
fn rejects_rtc_backed_gpio_provisioning_before_any_rom_is_loaded() {
    let mut cartridge = GbaCartridge::new();

    let provision_error = cartridge.provision_rtc_backed_gpio(true).unwrap_err();

    assert_eq!(
        provision_error.message(),
        "gba cartridge RTC-backed GPIO provisioning requires cartridge ROM bytes to be loaded first"
    );
}

#[test]
fn rejects_light_sensor_provisioning_before_any_rom_is_loaded() {
    let mut cartridge = GbaCartridge::new();

    let provision_error = cartridge.provision_light_sensor(true).unwrap_err();

    assert_eq!(
        provision_error.message(),
        "gba cartridge light-sensor provisioning requires cartridge ROM bytes to be loaded first"
    );
}

#[test]
fn rejects_gyro_sensor_provisioning_before_any_rom_is_loaded() {
    let mut cartridge = GbaCartridge::new();

    let provision_error = cartridge.provision_gyro_sensor(true).unwrap_err();

    assert_eq!(
        provision_error.message(),
        "gba cartridge gyro-sensor provisioning requires cartridge ROM bytes to be loaded first"
    );
}

#[test]
fn rejects_rumble_provisioning_before_any_rom_is_loaded() {
    let mut cartridge = GbaCartridge::new();

    let provision_error = cartridge.provision_rumble(true).unwrap_err();

    assert_eq!(
        provision_error.message(),
        "gba cartridge rumble provisioning requires cartridge ROM bytes to be loaded first"
    );
}

#[test]
fn rejects_tilt_sensor_provisioning_before_any_rom_is_loaded() {
    let mut cartridge = GbaCartridge::new();

    let provision_error = cartridge.provision_tilt_sensor(true).unwrap_err();

    assert_eq!(
        provision_error.message(),
        "gba cartridge tilt-sensor provisioning requires cartridge ROM bytes to be loaded first"
    );
}

#[test]
fn rejects_light_sensor_luminance_without_a_provisioned_light_sensor() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let provision_error = cartridge.set_light_sensor_luminance_level(3).unwrap_err();

    assert_eq!(
        provision_error.message(),
        "gba cartridge light-sensor luminance requires a provisioned light sensor"
    );
}

#[test]
fn rejects_gyro_sensor_sample_without_a_provisioned_gyro_sensor() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let provision_error = cartridge.set_gyro_sensor_sample(0x0ABC).unwrap_err();

    assert_eq!(provision_error.message(), "gba cartridge gyro-sensor sample requires a provisioned gyro sensor");
}

#[test]
fn rejects_tilt_sensor_sample_levels_without_a_provisioned_tilt_sensor() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let provision_error = cartridge
        .set_tilt_sensor_sample_levels(0x0321, 0x0456)
        .unwrap_err();

    assert_eq!(
        provision_error.message(),
        "gba cartridge tilt-sensor sample levels require a provisioned tilt sensor"
    );
}

#[test]
fn rejects_incompatible_save_byte_lengths_for_detected_save_devices() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let load_error = cartridge.load_save_bytes(&vec![0xFF; 0x0001_0000]).unwrap_err();

    assert_eq!(
        load_error.message(),
        "gba cartridge save data length 65536 bytes is incompatible with detected Sram save storage"
    );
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
    assert_eq!(cartridge.rtc_control(), Some(0x40));

    let gpio = cartridge.gpio_mut_for_testing().unwrap();
    write_gpio_command_byte(gpio, build_rtc_command_byte(4, false));
    write_gpio_data_byte(gpio, 0x00);
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0000);

    write_gpio_command_byte(gpio, build_rtc_command_byte(4, true));
    assert_eq!(read_gpio_data_byte(gpio), 0x00);

    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x0001);
    assert_eq!(read_gpio_low_byte(gpio, GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS), 0x01);
    assert_eq!(cartridge.rtc_control(), Some(0x00));
}

#[test]
fn supports_rtc_datetime_reads_through_gpio() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    assert_eq!(cartridge.rtc_time_bytes(), Some([0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x00]));

    let gpio = cartridge.gpio_mut_for_testing().unwrap();
    write_gpio_command_byte(gpio, build_rtc_command_byte(2, true));

    assert_eq!(read_gpio_data_byte(gpio), 0x00);
    assert_eq!(read_gpio_data_byte(gpio), 0x01);
    assert_eq!(read_gpio_data_byte(gpio), 0x01);
    assert_eq!(read_gpio_data_byte(gpio), 0x06);
    assert_eq!(read_gpio_data_byte(gpio), 0x00);
    assert_eq!(read_gpio_data_byte(gpio), 0x00);
    assert_eq!(read_gpio_data_byte(gpio), 0x00);
    assert_eq!(cartridge.rtc_time_bytes(), Some([0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x00]));
}

#[test]
fn advances_rtc_time_bytes_after_a_second_of_emulated_cycles() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.advance_rtc_cycles(GBA_RTC_SECOND_CYCLE_COUNT);

    assert_eq!(cartridge.rtc_time_bytes(), Some([0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x01]));
}

#[test]
fn supports_light_sensor_threshold_reads_through_gpio() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_light_sensor(true).unwrap();
    cartridge.set_light_sensor_luminance_level(3).unwrap();

    let gpio = cartridge.gpio_mut_for_testing().unwrap();
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x0001);
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, 0x0007);

    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0002);
    assert_eq!(read_gpio_low_byte(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS), 0x02);

    assert_eq!(clock_light_sensor_once(gpio), 0x01);
    assert_eq!(clock_light_sensor_once(gpio), 0x01);
    assert_eq!(clock_light_sensor_once(gpio), 0x09);
}

#[test]
fn supports_gyro_sensor_serial_reads_through_gpio_pin_two() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_gyro_sensor(true).unwrap();
    cartridge.set_gyro_sensor_sample(0x0ABC).unwrap();

    let gpio = cartridge.gpio_mut_for_testing().unwrap();
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x0001);
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, 0x0003);

    assert_eq!(read_gyro_sample(gpio), 0x0ABC);
}

#[test]
fn supports_rumble_state_updates_through_gpio_pin_three() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_rumble(true).unwrap();

    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x01)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, 0x08)
        .unwrap();

    assert!(!cartridge.rumble_active());

    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x08)
        .unwrap();
    assert!(cartridge.rumble_active());

    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x00)
        .unwrap();
    assert!(!cartridge.rumble_active());
}

#[test]
fn supports_tilt_sensor_sampling_and_byte_reads() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_tilt_sensor(true).unwrap();
    cartridge.set_tilt_sensor_sample_levels(0x0345, 0x0678).unwrap();

    cartridge
        .write_u8(GBA_CARTRIDGE_TILT_SENSOR_WRITE_ENABLE_LOCAL_ADDRESS, 0x55)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_TILT_SENSOR_SAMPLE_LOCAL_ADDRESS, 0xAA)
        .unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_TILT_SENSOR_X_LOW_LOCAL_ADDRESS)
            .unwrap(),
        0x45
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_TILT_SENSOR_X_HIGH_LOCAL_ADDRESS)
            .unwrap(),
        0x83
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_TILT_SENSOR_Y_LOW_LOCAL_ADDRESS)
            .unwrap(),
        0x78
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_TILT_SENSOR_Y_HIGH_LOCAL_ADDRESS)
            .unwrap(),
        0x06
    );
}

#[test]
fn can_provision_e_reader_for_flash1m_cartridges() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    assert!(cartridge.provisioned_e_reader());
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_D000)
            .unwrap(),
        GbaCartridgeEReader::calibration_template()[0]
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_E000)
            .unwrap(),
        GbaCartridgeEReader::calibration_template()[0]
    );
}

#[test]
fn rejects_e_reader_provisioning_without_flash1m_save_storage() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let provision_error = cartridge.provision_e_reader(true).unwrap_err();

    assert_eq!(
        provision_error.message(),
        "gba cartridge e-reader provisioning requires Flash1M save storage to be provisioned first"
    );
}

#[test]
fn backfills_blank_loaded_flash1m_save_bytes_with_e_reader_calibration_data() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let save_bytes = vec![0xFF; 0x0002_0000];

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.load_save_bytes(&save_bytes).unwrap();
    cartridge.provision_e_reader(true).unwrap();

    let template = GbaCartridgeEReader::calibration_template();
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_D000 + template.len() as u32 - 1)
            .unwrap(),
        *template.last().unwrap()
    );
}

#[test]
fn routes_e_reader_rom_and_flash_register_accesses_through_the_cartridge() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    let mut queued_scanline_block = [0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT];
    queued_scanline_block[0] = 0xABCD;
    cartridge
        .queue_e_reader_scan_card(vec![queued_scanline_block])
        .unwrap();
    set_e_reader_scan_enabled(&mut cartridge, true);

    cartridge.write_u8(0x00F8_0000, 0x07).unwrap();
    assert_eq!(cartridge.read_u8(0x00F8_0000).unwrap(), 0x07);
    assert_eq!(cartridge.read_u8(0x00FC_0000).unwrap(), 0xCD);
    assert_eq!(cartridge.read_u8(0x00FC_0001).unwrap(), 0xAB);

    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0, 0x52)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1, 0x32)
        .unwrap();
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0)
            .unwrap(),
        0x52
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1)
            .unwrap(),
        0xB2
    );

    cartridge.write_u8(0x00FA_0000, 0x02).unwrap();
    assert_eq!(cartridge.read_u8(0x00FA_0000).unwrap(), 0x04);
}

#[test]
fn supports_e_reader_serial_register_reads_and_writes() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x5C);
}

#[test]
fn ignores_writes_to_read_only_e_reader_serial_registers() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x57);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x57);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x00);
}

#[test]
fn reads_zero_from_non_existent_e_reader_serial_registers_instead_of_panicking() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_select_serial_register(&mut cartridge, 0x5B);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x00);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x00);
}

#[test]
fn restarting_an_e_reader_serial_session_after_an_aborted_byte_discards_stale_bits() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_bits(&mut cartridge, 0xF0, 4);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scan_control_interrupts_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    set_e_reader_scan_enabled(&mut cartridge, true);
    set_e_reader_scan_enabled(&mut cartridge, false);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scan_control_interrupts_a_high_clock_phase_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    write_e_reader_control0(&mut cartridge, 0x07);
    write_e_reader_control0(&mut cartridge, 0x18);
    write_e_reader_control0(&mut cartridge, 0x08);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scanline_control_interrupts_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    advance_e_reader_scanline(&mut cartridge);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scanline_control_interrupts_a_partial_read_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    write_e_reader_control1(&mut cartridge, 0x00);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scanline_control_interrupts_a_partial_write_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_bits(&mut cartridge, 0x10, 3);
    write_e_reader_control1(&mut cartridge, 0x00);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scanline_control_interrupts_a_high_clock_partial_write_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    write_e_reader_control0(&mut cartridge, 0x07);
    write_e_reader_control1(&mut cartridge, 0x00);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scanline_control_interrupts_a_high_clock_partial_read_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    write_e_reader_control0(&mut cartridge, 0x02);
    write_e_reader_control1(&mut cartridge, 0x00);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scan_control_interrupts_a_partial_read_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    assert_eq!(e_reader_read_serial_bits(&mut cartridge, 3), 0x02);
    write_e_reader_control0(&mut cartridge, 0x02);
    write_e_reader_control0(&mut cartridge, 0x18);
    write_e_reader_control0(&mut cartridge, 0x08);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scan_control_interrupts_a_partial_write_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_bits(&mut cartridge, 0x10, 3);
    set_e_reader_scan_enabled(&mut cartridge, true);
    set_e_reader_scan_enabled(&mut cartridge, false);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scan_control_interrupts_a_high_clock_partial_write_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    write_e_reader_control0(&mut cartridge, 0x07);
    set_e_reader_scan_enabled(&mut cartridge, true);
    set_e_reader_scan_enabled(&mut cartridge, false);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scan_control_interrupts_a_high_clock_partial_read_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    write_e_reader_control0(&mut cartridge, 0x02);
    set_e_reader_scan_enabled(&mut cartridge, true);
    set_e_reader_scan_enabled(&mut cartridge, false);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_reset_interrupts_a_partial_write_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_bits(&mut cartridge, 0x10, 3);

    reset_e_reader(&mut cartridge);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0)
            .unwrap(),
        0x00
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1)
            .unwrap(),
        0x80
    );

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_reset_interrupts_a_high_clock_partial_write_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    write_e_reader_control0(&mut cartridge, 0x07);

    reset_e_reader(&mut cartridge);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0)
            .unwrap(),
        0x00
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1)
            .unwrap(),
        0x80
    );

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_reset_interrupts_a_partial_read_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    assert_eq!(e_reader_read_serial_bits(&mut cartridge, 3), 0x02);

    reset_e_reader(&mut cartridge);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0)
            .unwrap(),
        0x00
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1)
            .unwrap(),
        0x80
    );

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_reset_interrupts_a_high_clock_partial_read_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    write_e_reader_control0(&mut cartridge, 0x02);

    reset_e_reader(&mut cartridge);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0)
            .unwrap(),
        0x00
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1)
            .unwrap(),
        0x80
    );

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn rejects_e_reader_scan_card_queueing_without_a_provisioned_e_reader() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();

    let queue_error = cartridge
        .queue_e_reader_scan_card_bytes(&build_e_reader_scan_card_bytes_from_blocks(&[build_e_reader_scanline_block(0x1200)]))
        .unwrap_err();

    assert_eq!(
        queue_error.message(),
        "gba cartridge e-reader scan-card queueing requires a provisioned e-reader"
    );
}

#[test]
fn e_reader_scan_status_starts_idle_after_queueing_cards() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![build_e_reader_scanline_block(0x1200)])
        .unwrap();

    let scan_status = cartridge.e_reader_scan_status().unwrap();

    assert!(!scan_status.scan_enabled());
    assert_eq!(scan_status.scan_x(), 0);
    assert_eq!(scan_status.scan_y(), 0);
    assert_eq!(scan_status.configured_scan_height(), 0);
    assert!(!scan_status.current_scanline_block_loaded());
    assert_eq!(scan_status.activated_scan_card_count(), 0);
    assert_eq!(scan_status.queued_scan_card_count(), 1);
    assert_eq!(scan_status.active_scan_card_scanline_block_count(), 0);
    assert_eq!(scan_status.remaining_scanline_block_count(), 0);
}

#[test]
fn e_reader_scan_status_tracks_active_scan_progress() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![
            build_e_reader_scanline_block(0x1200),
            build_e_reader_scanline_block(0x3400),
        ])
        .unwrap();
    set_e_reader_scan_height(&mut cartridge, 2);

    set_e_reader_scan_enabled(&mut cartridge, true);
    let initial_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(initial_scan_status.scan_enabled());
    assert_eq!(initial_scan_status.scan_x(), 0);
    assert_eq!(initial_scan_status.scan_y(), 0);
    assert_eq!(initial_scan_status.configured_scan_height(), 2);
    assert!(initial_scan_status.current_scanline_block_loaded());
    assert_eq!(initial_scan_status.activated_scan_card_count(), 1);
    assert_eq!(initial_scan_status.queued_scan_card_count(), 0);
    assert_eq!(initial_scan_status.active_scan_card_scanline_block_count(), 2);
    assert_eq!(initial_scan_status.remaining_scanline_block_count(), 1);

    advance_e_reader_scanline(&mut cartridge);
    let advanced_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(advanced_scan_status.scan_enabled());
    assert_eq!(advanced_scan_status.scan_x(), 0);
    assert_eq!(advanced_scan_status.scan_y(), 1);
    assert_eq!(advanced_scan_status.configured_scan_height(), 2);
    assert!(advanced_scan_status.current_scanline_block_loaded());
    assert_eq!(advanced_scan_status.activated_scan_card_count(), 1);
    assert_eq!(advanced_scan_status.queued_scan_card_count(), 0);
    assert_eq!(advanced_scan_status.active_scan_card_scanline_block_count(), 2);
    assert_eq!(advanced_scan_status.remaining_scanline_block_count(), 0);

    set_e_reader_scan_enabled(&mut cartridge, false);
    let paused_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(!paused_scan_status.scan_enabled());
    assert_eq!(paused_scan_status.scan_x(), 0);
    assert_eq!(paused_scan_status.scan_y(), 1);
    assert_eq!(paused_scan_status.configured_scan_height(), 2);
    assert!(paused_scan_status.current_scanline_block_loaded());
    assert_eq!(paused_scan_status.activated_scan_card_count(), 1);
    assert_eq!(paused_scan_status.queued_scan_card_count(), 0);
    assert_eq!(paused_scan_status.active_scan_card_scanline_block_count(), 2);
    assert_eq!(paused_scan_status.remaining_scanline_block_count(), 0);
}

#[test]
fn e_reader_scan_control_reports_led_scaled_game_pak_irq_delay_cycles() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB2, 0x00)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB3, 0x30)
        .unwrap();

    let first_request = cartridge
        .write_u8_and_report_game_pak_interrupt(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0, 0x18)
        .unwrap();
    let second_request = cartridge
        .write_u8_and_report_game_pak_interrupt(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0, 0x18)
        .unwrap();

    assert!(!first_request.requested());
    assert!(second_request.requested());
    assert_eq!(second_request.additional_irq_entry_delay_cycles(), 0x4000);
}

#[test]
fn e_reader_scan_status_distinguishes_a_latched_last_scanline_block_from_exhausted_scan_data() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![build_e_reader_scanline_block(0x1200)])
        .unwrap();

    set_e_reader_scan_enabled(&mut cartridge, true);
    let active_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(active_scan_status.scan_enabled());
    assert!(active_scan_status.current_scanline_block_loaded());
    assert_eq!(active_scan_status.activated_scan_card_count(), 1);
    assert_eq!(active_scan_status.queued_scan_card_count(), 0);
    assert_eq!(active_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(cartridge.queued_e_reader_scan_card_count(), 0);
    assert_eq!(active_scan_status.remaining_scanline_block_count(), 0);

    advance_e_reader_scanline(&mut cartridge);
    let exhausted_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(exhausted_scan_status.scan_enabled());
    assert!(!exhausted_scan_status.current_scanline_block_loaded());
    assert_eq!(exhausted_scan_status.activated_scan_card_count(), 1);
    assert_eq!(exhausted_scan_status.queued_scan_card_count(), 0);
    assert_eq!(exhausted_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(exhausted_scan_status.remaining_scanline_block_count(), 0);
}

#[test]
fn e_reader_scan_status_reports_configured_scan_height_from_serial_registers() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    set_e_reader_scan_height(&mut cartridge, 0x0123);

    let scan_status = cartridge.e_reader_scan_status().unwrap();

    assert_eq!(scan_status.configured_scan_height(), 0x0123);
}

#[test]
fn e_reader_reset_register_preserves_active_scan_progress_metadata() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![
            build_e_reader_scanline_block(0x1200),
            build_e_reader_scanline_block(0x3400),
        ])
        .unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![build_e_reader_scanline_block(0x5600)])
        .unwrap();
    set_e_reader_scan_height(&mut cartridge, 2);

    set_e_reader_scan_enabled(&mut cartridge, true);
    advance_e_reader_scanline(&mut cartridge);
    advance_e_reader_scanline(&mut cartridge);

    let scan_status_before_reset = cartridge.e_reader_scan_status().unwrap();
    assert!(scan_status_before_reset.scan_enabled());
    assert_eq!(scan_status_before_reset.scan_x(), 210);
    assert_eq!(scan_status_before_reset.scan_y(), 0);
    assert_eq!(scan_status_before_reset.configured_scan_height(), 2);
    assert!(!scan_status_before_reset.current_scanline_block_loaded());
    assert_eq!(scan_status_before_reset.activated_scan_card_count(), 1);
    assert_eq!(scan_status_before_reset.queued_scan_card_count(), 1);
    assert_eq!(scan_status_before_reset.active_scan_card_scanline_block_count(), 2);
    assert_eq!(scan_status_before_reset.remaining_scanline_block_count(), 0);

    reset_e_reader(&mut cartridge);

    let scan_status_after_reset = cartridge.e_reader_scan_status().unwrap();
    assert!(!scan_status_after_reset.scan_enabled());
    assert_eq!(scan_status_after_reset.scan_x(), 210);
    assert_eq!(scan_status_after_reset.scan_y(), 0);
    assert_eq!(scan_status_after_reset.configured_scan_height(), 2);
    assert!(!scan_status_after_reset.current_scanline_block_loaded());
    assert_eq!(scan_status_after_reset.activated_scan_card_count(), 1);
    assert_eq!(scan_status_after_reset.queued_scan_card_count(), 1);
    assert_eq!(scan_status_after_reset.active_scan_card_scanline_block_count(), 2);
    assert_eq!(scan_status_after_reset.remaining_scanline_block_count(), 0);
    assert_eq!(read_e_reader_data_word(&cartridge, 0), 0x0000);
}

#[test]
fn restarting_e_reader_scan_after_reset_before_advancing_to_the_next_scan_column_restarts_the_active_card() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let first_card_block = build_e_reader_scanline_block(0x1200);
    let second_card_block = build_e_reader_scanline_block(0x5600);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![first_card_block])
        .unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![second_card_block])
        .unwrap();

    set_e_reader_scan_enabled(&mut cartridge, true);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x1200));

    reset_e_reader(&mut cartridge);
    set_e_reader_scan_enabled(&mut cartridge, true);

    let restarted_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(restarted_scan_status.scan_enabled());
    assert_eq!(restarted_scan_status.scan_x(), 0);
    assert_eq!(restarted_scan_status.scan_y(), 0);
    assert!(restarted_scan_status.current_scanline_block_loaded());
    assert_eq!(restarted_scan_status.activated_scan_card_count(), 1);
    assert_eq!(restarted_scan_status.queued_scan_card_count(), 1);
    assert_eq!(restarted_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(restarted_scan_status.remaining_scanline_block_count(), 0);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x1200));
}

#[test]
fn restarting_e_reader_scan_after_reset_after_advancing_to_the_next_scan_column_consumes_the_next_queued_scan_card() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let first_card_block = build_e_reader_scanline_block(0x1200);
    let second_card_block = build_e_reader_scanline_block(0x5600);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![first_card_block])
        .unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![second_card_block])
        .unwrap();
    set_e_reader_scan_height(&mut cartridge, 1);

    set_e_reader_scan_enabled(&mut cartridge, true);
    advance_e_reader_scanline(&mut cartridge);
    assert_e_reader_data_words(&cartridge, &[0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT]);

    reset_e_reader(&mut cartridge);
    set_e_reader_scan_enabled(&mut cartridge, true);

    let restarted_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(restarted_scan_status.scan_enabled());
    assert_eq!(restarted_scan_status.scan_x(), 0);
    assert_eq!(restarted_scan_status.scan_y(), 0);
    assert!(restarted_scan_status.current_scanline_block_loaded());
    assert_eq!(restarted_scan_status.activated_scan_card_count(), 2);
    assert_eq!(restarted_scan_status.queued_scan_card_count(), 0);
    assert_eq!(restarted_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(restarted_scan_status.remaining_scanline_block_count(), 0);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x5600));
}

#[test]
fn queued_e_reader_scan_card_bytes_pack_little_endian_words_and_zero_pad_partial_blocks() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let mut scan_card_bytes = vec![0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 5];

    scan_card_bytes[0..2].copy_from_slice(&0x1234u16.to_le_bytes());
    scan_card_bytes[2..4].copy_from_slice(&0x5678u16.to_le_bytes());
    scan_card_bytes[GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT..GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 5]
        .copy_from_slice(&[0xBC, 0x9A, 0xF0, 0xDE, 0x55]);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card_bytes(&scan_card_bytes)
        .unwrap();

    set_e_reader_scan_enabled(&mut cartridge, true);
    assert_eq!(read_e_reader_data_word(&cartridge, 0), 0x1234);
    assert_eq!(read_e_reader_data_word(&cartridge, 1), 0x5678);
    assert_eq!(read_e_reader_data_word(&cartridge, 2), 0x0000);

    advance_e_reader_scanline(&mut cartridge);
    assert_eq!(read_e_reader_data_word(&cartridge, 0), 0x9ABC);
    assert_eq!(read_e_reader_data_word(&cartridge, 1), 0xDEF0);
    assert_eq!(read_e_reader_data_word(&cartridge, 2), 0x0055);
    assert_eq!(read_e_reader_data_word(&cartridge, 3), 0x0000);
}

#[test]
fn queued_e_reader_scan_cards_feed_scanline_blocks_in_order() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let first_block = build_e_reader_scanline_block(0x1200);
    let second_block = build_e_reader_scanline_block(0x3400);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![first_block, second_block])
        .unwrap();

    set_e_reader_scan_enabled(&mut cartridge, true);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x1200));

    advance_e_reader_scanline(&mut cartridge);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x3400));

    advance_e_reader_scanline(&mut cartridge);
    assert_e_reader_data_words(&cartridge, &[0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT]);
}

#[test]
fn restarting_e_reader_scan_before_advancing_to_the_next_scan_column_restarts_the_active_card() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let first_card_block = build_e_reader_scanline_block(0x1200);
    let second_card_block = build_e_reader_scanline_block(0x5600);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![first_card_block])
        .unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![second_card_block])
        .unwrap();

    set_e_reader_scan_enabled(&mut cartridge, true);
    let first_card_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert_eq!(first_card_scan_status.activated_scan_card_count(), 1);
    assert_eq!(first_card_scan_status.queued_scan_card_count(), 1);
    assert_eq!(first_card_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x1200));

    set_e_reader_scan_enabled(&mut cartridge, false);
    set_e_reader_scan_enabled(&mut cartridge, true);
    let restarted_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert_eq!(restarted_scan_status.activated_scan_card_count(), 1);
    assert_eq!(restarted_scan_status.queued_scan_card_count(), 1);
    assert_eq!(restarted_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(restarted_scan_status.remaining_scanline_block_count(), 1);
    advance_e_reader_scanline(&mut cartridge);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x1200));
}

#[test]
fn restarting_e_reader_scan_after_advancing_to_the_next_scan_column_consumes_the_next_queued_scan_card() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let first_card_block = build_e_reader_scanline_block(0x1200);
    let second_card_block = build_e_reader_scanline_block(0x5600);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![first_card_block])
        .unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![second_card_block])
        .unwrap();
    set_e_reader_scan_height(&mut cartridge, 1);

    set_e_reader_scan_enabled(&mut cartridge, true);
    let first_card_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert_eq!(first_card_scan_status.activated_scan_card_count(), 1);
    assert_eq!(first_card_scan_status.queued_scan_card_count(), 1);
    assert_eq!(first_card_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(first_card_scan_status.scan_x(), 0);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x1200));

    advance_e_reader_scanline(&mut cartridge);
    let advanced_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert_eq!(advanced_scan_status.scan_x(), 210);
    assert_eq!(advanced_scan_status.scan_y(), 0);
    assert_eq!(advanced_scan_status.activated_scan_card_count(), 1);
    assert_eq!(advanced_scan_status.queued_scan_card_count(), 1);
    assert_eq!(advanced_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_e_reader_data_words(&cartridge, &[0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT]);

    set_e_reader_scan_enabled(&mut cartridge, false);
    set_e_reader_scan_enabled(&mut cartridge, true);
    let second_card_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert_eq!(second_card_scan_status.activated_scan_card_count(), 2);
    assert_eq!(second_card_scan_status.queued_scan_card_count(), 0);
    assert_eq!(second_card_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(second_card_scan_status.scan_x(), 0);
    assert_eq!(second_card_scan_status.remaining_scanline_block_count(), 1);
    advance_e_reader_scanline(&mut cartridge);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x5600));

    set_e_reader_scan_enabled(&mut cartridge, false);
    set_e_reader_scan_enabled(&mut cartridge, true);
    let empty_restart_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert_eq!(empty_restart_scan_status.activated_scan_card_count(), 0);
    assert_eq!(empty_restart_scan_status.queued_scan_card_count(), 0);
    assert_eq!(empty_restart_scan_status.active_scan_card_scanline_block_count(), 0);
    assert_eq!(empty_restart_scan_status.remaining_scanline_block_count(), 0);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x5600));

    advance_e_reader_scanline(&mut cartridge);
    assert_e_reader_data_words(&cartridge, &[0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT]);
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

fn build_test_rtc_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = build_test_rom(rom_byte_count);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"SIIRTC_V");

    rom_bytes
}

fn expected_open_bus_byte(local_address: u32) -> u8 {
    (((local_address >> 1) >> ((local_address & 0x1) * 8)) & 0xFF) as u8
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

fn e_reader_begin_serial_session(cartridge: &mut GbaCartridge) {
    write_e_reader_control0(cartridge, 0x03);
    write_e_reader_control0(cartridge, 0x02);
    write_e_reader_control0(cartridge, 0x00);
}

fn e_reader_end_serial_session(cartridge: &mut GbaCartridge) {
    write_e_reader_control0(cartridge, 0x06);
    write_e_reader_control0(cartridge, 0x07);
}

fn reset_e_reader(cartridge: &mut GbaCartridge) {
    cartridge.write_u8(0x00FA_0000, 0x02).unwrap();
}

fn advance_e_reader_scanline(cartridge: &mut GbaCartridge) {
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1, 0x00)
        .unwrap();
}

fn assert_e_reader_data_words(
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

fn build_e_reader_scanline_block(seed: u16) -> [u16; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT] {
    let mut words = [0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT];
    for (word_index, word) in words.iter_mut().enumerate() {
        *word = seed.wrapping_add(word_index as u16);
    }

    words
}

fn build_e_reader_scan_card_bytes_from_blocks(scanline_blocks: &[[u16; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT]]) -> Vec<u8> {
    let mut scan_card_bytes = Vec::with_capacity(scanline_blocks.len() * GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT);

    for scanline_block in scanline_blocks {
        for word in scanline_block {
            scan_card_bytes.extend_from_slice(&word.to_le_bytes());
        }
    }

    scan_card_bytes
}

fn read_e_reader_data_word(
    cartridge: &GbaCartridge,
    word_index: usize,
) -> u16 {
    let data_word_address = 0x00FC_0000 + (word_index as u32 * 2);
    let low_byte = cartridge.read_u8(data_word_address).unwrap();
    let high_byte = cartridge.read_u8(data_word_address + 1).unwrap();

    u16::from_le_bytes([low_byte, high_byte])
}

fn set_e_reader_scan_enabled(
    cartridge: &mut GbaCartridge,
    scan_enabled: bool,
) {
    let control_value = if scan_enabled { 0x18 } else { 0x08 };
    write_e_reader_control0(cartridge, control_value);
    if scan_enabled {
        write_e_reader_control0(cartridge, control_value);
    }
}

fn set_e_reader_scan_height(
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

fn e_reader_select_serial_register(
    cartridge: &mut GbaCartridge,
    register_index: u8,
) {
    e_reader_begin_serial_session(cartridge);
    e_reader_write_serial_byte(cartridge, 0x22);
    e_reader_write_serial_byte(cartridge, register_index);
    e_reader_end_serial_session(cartridge);
}

fn e_reader_write_serial_byte(
    cartridge: &mut GbaCartridge,
    value: u8,
) {
    e_reader_write_serial_bits(cartridge, value, 8);
}

fn e_reader_write_serial_bits(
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

fn e_reader_read_serial_byte(cartridge: &mut GbaCartridge) -> u8 {
    e_reader_read_serial_bits(cartridge, 8)
}

fn e_reader_read_serial_bits(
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

fn write_e_reader_control0(
    cartridge: &mut GbaCartridge,
    control_value: u8,
) {
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0, control_value)
        .unwrap();
}

fn write_e_reader_control1(
    cartridge: &mut GbaCartridge,
    control_value: u8,
) {
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1, control_value)
        .unwrap();
}

fn clock_light_sensor_once(gpio: &mut crate::gba_cartridge_gpio::GbaCartridgeGpio) -> u8 {
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0000);
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0001);
    read_gpio_low_byte(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS)
}

fn read_gyro_sample(gpio: &mut crate::gba_cartridge_gpio::GbaCartridgeGpio) -> u16 {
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
