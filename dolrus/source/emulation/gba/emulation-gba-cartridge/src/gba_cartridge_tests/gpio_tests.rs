use emulation_common_bus::BusDevice;

use super::test_support::{
    GBA_RTC_SECOND_CYCLE_COUNT, build_test_persistent_rtc_save_bytes, build_test_rom, build_test_rtc_rom, clock_light_sensor_once, read_gyro_sample,
};
use crate::GbaCartridge;
use crate::gba_cartridge_gpio::{
    GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, build_rtc_command_byte,
    read_gpio_data_byte, read_gpio_low_byte, write_gpio_command_byte, write_gpio_data_byte, write_gpio_halfword,
};
use crate::gba_cartridge_tilt_sensor::{
    GBA_CARTRIDGE_TILT_SENSOR_SAMPLE_LOCAL_ADDRESS, GBA_CARTRIDGE_TILT_SENSOR_WRITE_ENABLE_LOCAL_ADDRESS, GBA_CARTRIDGE_TILT_SENSOR_X_HIGH_LOCAL_ADDRESS,
    GBA_CARTRIDGE_TILT_SENSOR_X_LOW_LOCAL_ADDRESS, GBA_CARTRIDGE_TILT_SENSOR_Y_HIGH_LOCAL_ADDRESS, GBA_CARTRIDGE_TILT_SENSOR_Y_LOW_LOCAL_ADDRESS,
};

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
fn supports_rtc_datetime_reads_with_pm_flag_after_switching_to_12_hour_mode() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);
    let persistent_save_bytes = build_test_persistent_rtc_save_bytes(0x0002_0000, 0x40, [0x24, 0x12, 0x31, 0x02, 0x23, 0x59, 0x58], 0);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.load_save_bytes(&persistent_save_bytes).unwrap();

    let gpio = cartridge.gpio_mut_for_testing().unwrap();
    write_gpio_command_byte(gpio, build_rtc_command_byte(4, false));
    write_gpio_data_byte(gpio, 0x00);
    write_gpio_halfword(gpio, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x0000);

    write_gpio_command_byte(gpio, build_rtc_command_byte(2, true));

    assert_eq!(read_gpio_data_byte(gpio), 0x24);
    assert_eq!(read_gpio_data_byte(gpio), 0x12);
    assert_eq!(read_gpio_data_byte(gpio), 0x31);
    assert_eq!(read_gpio_data_byte(gpio), 0x02);
    assert_eq!(read_gpio_data_byte(gpio), 0x91);
    assert_eq!(read_gpio_data_byte(gpio), 0x59);
    assert_eq!(read_gpio_data_byte(gpio), 0x58);
    assert_eq!(cartridge.rtc_control(), Some(0x00));
    assert_eq!(cartridge.rtc_time_bytes(), Some([0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x58]));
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
fn advances_12_hour_rtc_time_bytes_across_midnight_while_preserving_date_rollover() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);
    let persistent_save_bytes = build_test_persistent_rtc_save_bytes(0x0002_0000, 0x00, [0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x59], 0);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.load_save_bytes(&persistent_save_bytes).unwrap();
    cartridge.advance_rtc_cycles(GBA_RTC_SECOND_CYCLE_COUNT);

    assert_eq!(cartridge.rtc_control(), Some(0x00));
    assert_eq!(cartridge.rtc_time_bytes(), Some([0x25, 0x01, 0x01, 0x03, 0x00, 0x00, 0x00]));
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
