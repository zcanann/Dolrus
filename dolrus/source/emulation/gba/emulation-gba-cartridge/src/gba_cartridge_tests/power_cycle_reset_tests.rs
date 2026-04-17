use emulation_common_bus::BusDevice;

use super::test_support::{
    build_e_reader_scan_card_bytes_from_blocks, build_e_reader_scanline_block, build_test_persistent_rtc_save_bytes, build_test_rtc_rom,
    enter_flash_command_mode, program_flash_byte, switch_flash_bank,
};
use crate::gba_cartridge_gpio::{GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS};
use crate::{GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GbaCartridge, GbaCartridgeSaveType};

#[test]
fn resetting_volatile_hardware_state_preserves_media_but_clears_live_cartridge_protocol_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);
    let persistent_save_bytes = build_test_persistent_rtc_save_bytes(0x0002_0000, 0x00, [0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x58], 0);
    let scanline_block = build_e_reader_scanline_block(0x5600);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_rtc_backed_gpio(true).unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge.provision_light_sensor(true).unwrap();
    cartridge.provision_gyro_sensor(true).unwrap();
    cartridge.provision_rumble(true).unwrap();
    cartridge.provision_tilt_sensor(true).unwrap();
    cartridge.load_save_bytes(&persistent_save_bytes).unwrap();
    cartridge.set_light_sensor_luminance_level(3).unwrap();
    cartridge.set_gyro_sensor_sample(0x0ABC).unwrap();
    cartridge.set_tilt_sensor_sample_levels(0x0345, 0x0678).unwrap();
    cartridge
        .queue_e_reader_scan_card_bytes(&build_e_reader_scan_card_bytes_from_blocks(&[scanline_block]))
        .unwrap();
    cartridge.set_e_reader_scan_enabled(true).unwrap();
    cartridge.set_e_reader_scan_height(14).unwrap();

    program_flash_byte(&mut cartridge, 0x0000, 0xA5);
    switch_flash_bank(&mut cartridge, 1);
    program_flash_byte(&mut cartridge, 0x0000, 0x3C);
    enter_flash_command_mode(&mut cartridge, 0x90);

    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_CONTROL_LOCAL_ADDRESS, 0x01)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DIRECTION_LOCAL_ADDRESS, 0x08)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_GPIO_DATA_LOCAL_ADDRESS, 0x08)
        .unwrap();

    cartridge.reset_volatile_hardware_state_preserving_media();

    let e_reader_scan_status = cartridge.e_reader_scan_status().unwrap();

    assert_eq!(cartridge.rtc_control(), Some(0x00));
    assert_eq!(cartridge.rtc_time_bytes(), Some([0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x58]));
    assert_eq!(cartridge.light_sensor_luminance_level(), Some(3));
    assert_eq!(cartridge.gyro_sensor_sample(), Some(0x0ABC));
    assert_eq!(cartridge.tilt_sensor_sample_levels(), Some((0x0345, 0x0678)));
    assert!(!cartridge.rumble_active());
    assert!(!e_reader_scan_status.scan_enabled());
    assert_eq!(e_reader_scan_status.scan_x(), 0);
    assert_eq!(e_reader_scan_status.scan_y(), 0);
    assert_eq!(e_reader_scan_status.activated_scan_card_count(), 0);
    assert_eq!(e_reader_scan_status.queued_scan_card_count(), 1);
    assert_eq!(e_reader_scan_status.active_scan_card_scanline_block_count(), 0);
    assert_eq!(e_reader_scan_status.remaining_scanline_block_count(), 0);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0000)
            .unwrap(),
        0xA5
    );

    switch_flash_bank(&mut cartridge, 1);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0000)
            .unwrap(),
        0x3C
    );
}
