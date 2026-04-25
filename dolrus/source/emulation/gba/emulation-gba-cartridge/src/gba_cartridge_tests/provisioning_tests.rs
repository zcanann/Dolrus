use emulation_common_bus::BusDevice;

use super::test_support::{build_test_persistent_rtc_save_bytes, build_test_rom, build_test_rtc_rom};
use crate::gba_cartridge_gpio::{GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS};
use crate::{GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GbaCartridge, GbaCartridgeSaveType};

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
fn preserves_loaded_rtc_state_when_rebuilding_gpio_to_add_another_device() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);
    let persistent_save_bytes = build_test_persistent_rtc_save_bytes(0x0001_0000, 0x40, [0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x58], 0);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash512))
        .unwrap();
    cartridge.load_save_bytes(&persistent_save_bytes).unwrap();
    cartridge.provision_light_sensor(true).unwrap();

    assert_eq!(cartridge.rtc_control(), Some(0x40));
    assert_eq!(cartridge.rtc_time_bytes(), Some([0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x58]));
    assert!(cartridge.provisioned_light_sensor());
}

#[test]
fn preserves_retained_host_gpio_configuration_when_rebuilding_gpio() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.provision_light_sensor(true).unwrap();
    cartridge.provision_gyro_sensor(true).unwrap();
    cartridge.set_light_sensor_luminance_level(3).unwrap();
    cartridge.set_gyro_sensor_sample(0x0ABC).unwrap();
    cartridge.provision_rumble(true).unwrap();

    assert_eq!(cartridge.light_sensor_luminance_level(), Some(3));
    assert_eq!(cartridge.gyro_sensor_sample(), Some(0x0ABC));
    assert!(cartridge.provisioned_rumble());
}

#[test]
fn preserves_live_gpio_register_surface_when_rebuilding_gpio() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x01)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, 0x05)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x05)
        .unwrap();

    cartridge.provision_light_sensor(true).unwrap();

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
fn preserves_live_rumble_state_when_rebuilding_gpio_to_add_another_device() {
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
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x08)
        .unwrap();
    assert!(cartridge.rumble_active());

    cartridge.provision_light_sensor(true).unwrap();

    assert!(cartridge.rumble_active());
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

    let expected_value = cartridge
        .read_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS)
        .unwrap();

    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x01)
        .unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS)
            .unwrap(),
        expected_value
    );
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
