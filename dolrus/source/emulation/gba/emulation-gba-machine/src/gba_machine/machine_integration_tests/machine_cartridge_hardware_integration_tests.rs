use emulation_gba_cartridge::GbaCartridgeSaveType;

use super::super::GbaMachine;
use crate::GbaCartridgeEepromCommandState;

#[test]
fn machine_cartridge_hardware_state_is_absent_without_a_loaded_cartridge() {
    let machine = GbaMachine::new().unwrap();

    assert_eq!(machine.cartridge_hardware_state().unwrap(), None);
}

#[test]
fn machine_cartridge_hardware_state_is_absent_for_plain_loaded_cartridges() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Sram))
        .unwrap();

    assert_eq!(machine.cartridge_hardware_state().unwrap(), None);
}

#[test]
fn machine_cartridge_hardware_state_reports_live_provisioned_cartridge_devices() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_rtc_backed_gpio(true).unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine.provision_cartridge_light_sensor(true).unwrap();
    machine.provision_cartridge_gyro_sensor(true).unwrap();
    machine.provision_cartridge_rumble(true).unwrap();
    machine.provision_cartridge_tilt_sensor(true).unwrap();
    machine.set_cartridge_light_sensor_luminance_level(3).unwrap();
    machine.set_cartridge_gyro_sensor_sample(0x0ABC).unwrap();
    machine
        .set_cartridge_tilt_sensor_sample_levels(0x0345, 0x0678)
        .unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine.set_cartridge_e_reader_scan_height(14).unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();

    assert!(cartridge_hardware_state.provisioned_rtc_gpio());
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert!(cartridge_hardware_state.provisioned_light_sensor());
    assert!(cartridge_hardware_state.provisioned_gyro_sensor());
    assert!(cartridge_hardware_state.provisioned_rumble());
    assert!(cartridge_hardware_state.provisioned_tilt_sensor());
    assert!(!cartridge_hardware_state.rumble_active());
    assert_eq!(cartridge_hardware_state.light_sensor_luminance_level(), Some(3));
    assert_eq!(cartridge_hardware_state.gyro_sensor_sample(), Some(0x0ABC));
    assert_eq!(cartridge_hardware_state.tilt_sensor_sample_levels(), Some((0x0345, 0x0678)));
}

#[test]
fn machine_cartridge_hardware_state_reports_live_eeprom_state_for_eeprom_backed_cartridges() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    let eeprom_state = cartridge_hardware_state.eeprom_state().unwrap();

    assert_eq!(eeprom_state.command(), GbaCartridgeEepromCommandState::None);
    assert!(!eeprom_state.busy());
    assert_eq!(eeprom_state.storage_byte_count(), 0x0200);
}

fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = vec![0u8; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_002Eu32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = compute_header_complement_check(&rom_bytes);

    rom_bytes
}

fn compute_header_complement_check(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, header_byte| running_sum.wrapping_add(*header_byte));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}
