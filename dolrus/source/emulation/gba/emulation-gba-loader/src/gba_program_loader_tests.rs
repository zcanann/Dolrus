use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;
use emulation_gba_cartridge::{GBA_CARTRIDGE_HEADER_BYTE_COUNT, GbaCartridgeHeader, GbaCartridgeRomLoadPlan, GbaCartridgeSaveType};
use emulation_gba_firmware::{GBA_FIRMWARE_BIOS_BYTE_COUNT, GBA_OFFICIAL_BIOS_CHECKSUM, GbaFirmwareImageKind};
use emulation_gba_machine::{GbaMachineArm7tdmiStaticPreparedImageIdentity, GbaMachineBootPath, GbaMachineStepOutcome};

use crate::{GbaCartridgeHardwareFeature, GbaProgramLoadRequest, GbaProgramLoader};

#[test]
fn loads_a_ready_to_run_machine_with_firmware_and_cartridge_metadata() {
    let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&GBA_OFFICIAL_BIOS_CHECKSUM.to_le_bytes());
    let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, Some((0x0100, b"FLASH1M_V")));

    let (machine, load_report) = GbaProgramLoader::load_machine(
        GbaProgramLoadRequest::new()
            .with_bios_bytes(&bios_bytes)
            .with_cartridge_rom_bytes(&cartridge_rom_bytes),
    )
    .unwrap();

    let firmware_metadata = load_report.firmware_metadata().unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(load_report.boot_path(), GbaMachineBootPath::Bios);
    assert_eq!(firmware_metadata.bios_checksum(), GBA_OFFICIAL_BIOS_CHECKSUM);
    assert_eq!(firmware_metadata.image_kind(), GbaFirmwareImageKind::OfficialGbaBios);
    assert_eq!(cartridge_metadata.detected_save_type(), Some(GbaCartridgeSaveType::Flash1M));
    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Flash1M));
    assert!(!cartridge_metadata.detected_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_light_sensor());
    assert!(!cartridge_metadata.provisioned_gyro_sensor());
    assert!(!cartridge_metadata.provisioned_rumble());
    assert!(!cartridge_metadata.provisioned_tilt_sensor());
    assert!(cartridge_metadata.required_hardware_features().is_empty());
    assert_eq!(cartridge_metadata.header().game_title_text(), "TEST GAME");
    assert_eq!(cartridge_metadata.header().game_code_text(), "ABCE");
    assert_eq!(cartridge_metadata.loaded_save_byte_count(), None);
    assert_eq!(cartridge_metadata.pristine_rom_byte_count(), 0x0002_0000);
    assert_eq!(cartridge_metadata.visible_rom_byte_count(), 0x0002_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0008
    );
}

#[test]
fn prefers_bios_boot_when_bios_cartridge_and_multiboot_media_are_all_present() {
    let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&GBA_OFFICIAL_BIOS_CHECKSUM.to_le_bytes());
    let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, Some((0x0100, b"FLASH1M_V")));
    let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();

    let (machine, load_report) = GbaProgramLoader::load_machine(
        GbaProgramLoadRequest::new()
            .with_bios_bytes(&bios_bytes)
            .with_cartridge_rom_bytes(&cartridge_rom_bytes)
            .with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes),
    )
    .unwrap();

    assert_eq!(load_report.boot_path(), GbaMachineBootPath::Bios);
    assert!(load_report.firmware_metadata().is_some());
    assert!(load_report.cartridge_metadata().is_some());
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0008
    );
}

#[test]
fn loads_a_skip_bios_machine_when_only_a_cartridge_is_present() {
    let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, None);

    let (machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

    assert_eq!(load_report.boot_path(), GbaMachineBootPath::SkipBios);
    assert!(load_report.firmware_metadata().is_none());
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0008
    );
}

#[test]
fn loads_existing_cartridge_save_bytes_into_the_machine_before_boot() {
    let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, Some((0x0100, b"SRAM_V")));
    let mut cartridge_save_bytes = vec![0xFF; 0x0000_8000];
    cartridge_save_bytes[0x1234] = 0x5A;
    cartridge_save_bytes[0x7FFF] = 0xC3;

    let (machine, load_report) = GbaProgramLoader::load_machine(
        GbaProgramLoadRequest::new()
            .with_cartridge_rom_bytes(&cartridge_rom_bytes)
            .with_cartridge_save_bytes(&cartridge_save_bytes),
    )
    .unwrap();

    assert_eq!(load_report.boot_path(), GbaMachineBootPath::SkipBios);
    assert_eq!(
        load_report
            .cartridge_metadata()
            .unwrap()
            .provisioned_save_type(),
        Some(GbaCartridgeSaveType::Sram)
    );
    assert_eq!(
        load_report
            .cartridge_metadata()
            .unwrap()
            .loaded_save_byte_count(),
        Some(0x0000_8000)
    );
    assert_eq!(machine.cartridge_save_bytes().unwrap(), Some(cartridge_save_bytes));
}

#[test]
fn loads_rtc_backed_cartridge_save_bytes_and_exports_a_persistent_rtc_trailer() {
    let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, Some((0x0100, b"FLASH1M_V")));
    let mut cartridge_save_bytes = vec![0xFF; 0x0002_0000];
    cartridge_rom_bytes[0x0120..0x0128].copy_from_slice(b"SIIRTC_V");
    cartridge_save_bytes[0x1234] = 0x5A;

    let (machine, load_report) = GbaProgramLoader::load_machine(
        GbaProgramLoadRequest::new()
            .with_cartridge_rom_bytes(&cartridge_rom_bytes)
            .with_cartridge_save_bytes(&cartridge_save_bytes),
    )
    .unwrap();

    let mut expected_persistent_save_bytes = cartridge_save_bytes.clone();
    expected_persistent_save_bytes.extend_from_slice(&[0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x00]);
    expected_persistent_save_bytes.push(0x40);
    expected_persistent_save_bytes.extend_from_slice(&0u64.to_le_bytes());

    assert_eq!(load_report.boot_path(), GbaMachineBootPath::SkipBios);
    assert!(
        load_report
            .cartridge_metadata()
            .unwrap()
            .provisioned_rtc_backed_gpio()
    );
    assert_eq!(
        load_report
            .cartridge_metadata()
            .unwrap()
            .loaded_save_byte_count(),
        Some(0x0002_0000)
    );
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert_eq!(cartridge_hardware_state.rtc_control(), Some(0x40));
    assert_eq!(cartridge_hardware_state.rtc_time_bytes(), Some([0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x00]));
    assert_eq!(machine.cartridge_save_bytes().unwrap(), Some(expected_persistent_save_bytes));
}

#[test]
fn prefers_skip_bios_cartridge_boot_when_cartridge_and_multiboot_media_are_present_without_bios() {
    let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, None);
    let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();

    let (machine, load_report) = GbaProgramLoader::load_machine(
        GbaProgramLoadRequest::new()
            .with_cartridge_rom_bytes(&cartridge_rom_bytes)
            .with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes),
    )
    .unwrap();

    assert_eq!(load_report.boot_path(), GbaMachineBootPath::SkipBios);
    assert!(load_report.firmware_metadata().is_none());
    assert!(load_report.cartridge_metadata().is_some());
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0008
    );
}

#[test]
fn loads_a_multiboot_machine_when_only_an_explicit_ewram_payload_is_present() {
    let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
    let (mut machine, load_report) =
        GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)).unwrap();

    assert_eq!(load_report.boot_path(), GbaMachineBootPath::Multiboot);
    assert!(load_report.firmware_metadata().is_none());
    assert!(load_report.cartridge_metadata().is_none());
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0200_00C8
    );

    let mut step_outcome = GbaMachineStepOutcome::default();
    machine.step_into(1, &mut step_outcome).unwrap();

    assert_eq!(step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0200_00CC
    );
}

#[test]
fn rejects_requests_that_do_not_supply_any_boot_media() {
    let load_error = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new()).unwrap_err();

    assert_eq!(
        load_error.message(),
        "gba program loader requires BIOS bytes, cartridge ROM media, or multiboot EWRAM payload bytes"
    );
}

#[test]
fn rejects_cartridge_save_bytes_without_a_cartridge_rom() {
    let cartridge_save_bytes = vec![0xFF; 0x0000_8000];

    let load_error = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_save_bytes(&cartridge_save_bytes)).unwrap_err();

    assert_eq!(
        load_error.message(),
        "gba program loader cartridge save bytes require cartridge ROM media in the same load request"
    );
}

#[test]
fn rejects_queued_e_reader_scan_cards_without_a_cartridge_rom() {
    let queued_e_reader_scan_card_bytes = [&[0x12, 0x34][..]];

    let load_error =
        GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_queued_e_reader_scan_card_bytes(&queued_e_reader_scan_card_bytes)).unwrap_err();

    assert_eq!(
        load_error.message(),
        "gba program loader queued e-reader scan cards require cartridge ROM media in the same load request"
    );
}

#[test]
fn rejects_queued_e_reader_scan_cards_for_cartridges_without_provisioned_e_reader_hardware() {
    let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, Some((0x0100, b"FLASH1M_V")));
    let queued_e_reader_scan_card_bytes = [&[0x12, 0x34][..]];

    let load_error = GbaProgramLoader::load_machine(
        GbaProgramLoadRequest::new()
            .with_cartridge_rom_bytes(&cartridge_rom_bytes)
            .with_queued_e_reader_scan_card_bytes(&queued_e_reader_scan_card_bytes),
    )
    .unwrap_err();

    assert_eq!(
        load_error.message(),
        "gba cartridge e-reader scan-card queueing requires a provisioned e-reader"
    );
}

#[test]
fn rejects_empty_multiboot_payload_requests() {
    let empty_multiboot_payload_bytes = [];

    let load_error =
        GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&empty_multiboot_payload_bytes)).unwrap_err();

    assert_eq!(load_error.message(), "gba multiboot payload requires at least one byte");
}

#[test]
fn rejects_invalid_cartridge_bytes_before_building_the_machine() {
    let invalid_cartridge_rom_bytes = [0u8; GBA_CARTRIDGE_HEADER_BYTE_COUNT - 1];

    let load_error = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&invalid_cartridge_rom_bytes)).unwrap_err();

    assert_eq!(load_error.message(), "gba cartridge header requires at least 192 bytes but received 191");
}

#[test]
fn reports_undetected_save_types_when_the_rom_has_no_standard_signature() {
    let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, None);

    let (_machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

    assert_eq!(load_report.cartridge_metadata().unwrap().detected_save_type(), None);
    assert_eq!(
        load_report
            .cartridge_metadata()
            .unwrap()
            .provisioned_save_type(),
        None
    );
}

#[test]
fn reports_provisioned_save_type_for_signatureless_carts_seeded_from_explicit_save_bytes() {
    let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, None);
    let cartridge_save_bytes = vec![0xFF; 0x0000_0200];

    let (machine, load_report) = GbaProgramLoader::load_machine(
        GbaProgramLoadRequest::new()
            .with_cartridge_rom_bytes(&cartridge_rom_bytes)
            .with_cartridge_save_bytes(&cartridge_save_bytes),
    )
    .unwrap();

    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(cartridge_metadata.detected_save_type(), None);
    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Eeprom));
    assert_eq!(cartridge_metadata.loaded_save_byte_count(), Some(0x0000_0200));
    assert_eq!(machine.cartridge_save_bytes().unwrap(), Some(cartridge_save_bytes));
}

#[test]
fn provisions_title_override_save_types_for_signatureless_roms() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"ALGP", None);

    let (machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(cartridge_metadata.detected_save_type(), None);
    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Eeprom));
    assert_eq!(machine.cartridge_provisioned_save_type().unwrap(), Some(GbaCartridgeSaveType::Eeprom));
    assert_eq!(machine.cartridge_save_bytes().unwrap(), Some(vec![0xFF; 0x0000_0200]));
}

#[test]
fn title_overrides_can_force_no_save_device_even_when_the_rom_signature_detects_one() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"AI2E", Some((0x0100, b"SRAM_V")));

    let (machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(cartridge_metadata.detected_save_type(), Some(GbaCartridgeSaveType::Sram));
    assert_eq!(cartridge_metadata.provisioned_save_type(), None);
    assert_eq!(machine.cartridge_provisioned_save_type().unwrap(), None);
    assert_eq!(machine.cartridge_save_bytes().unwrap(), None);
}

#[test]
fn title_overrides_can_preserve_autodetected_save_media_for_explicit_autodetect_titles() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"AA2P", Some((0x0100, b"SRAM_V")));

    let (machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(cartridge_metadata.detected_save_type(), Some(GbaCartridgeSaveType::Sram));
    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Sram));
    assert!(!cartridge_metadata.provisioned_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_light_sensor());
    assert!(!cartridge_metadata.provisioned_gyro_sensor());
    assert!(!cartridge_metadata.provisioned_rumble());
    assert!(!cartridge_metadata.provisioned_tilt_sensor());
    assert!(cartridge_metadata.required_hardware_features().is_empty());
    assert_eq!(machine.cartridge_provisioned_save_type().unwrap(), Some(GbaCartridgeSaveType::Sram));
    assert_eq!(machine.cartridge_save_bytes().unwrap(), Some(vec![0xFF; 0x0000_8000]));
}

#[test]
fn title_overrides_can_provision_rtc_backed_gpio_for_signatureless_roms() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"AXVE", None);

    let (machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(cartridge_metadata.detected_save_type(), None);
    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Flash1M));
    assert!(!cartridge_metadata.detected_rtc_backed_gpio());
    assert!(cartridge_metadata.provisioned_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_light_sensor());
    assert!(!cartridge_metadata.provisioned_gyro_sensor());
    assert!(!cartridge_metadata.provisioned_rumble());
    assert!(!cartridge_metadata.provisioned_tilt_sensor());
    assert_eq!(cartridge_metadata.required_hardware_features(), [GbaCartridgeHardwareFeature::RtcBackedGpio]);
    assert!(!machine.cartridge_detected_rtc_gpio().unwrap());
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_rtc_gpio());
    assert_eq!(machine.cartridge_provisioned_save_type().unwrap(), Some(GbaCartridgeSaveType::Flash1M));
}

#[test]
fn title_hardware_overrides_can_disable_spurious_detected_rtc_gpio() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"ALGP", Some((0x0100, b"SIIRTC_V")));

    let (machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert!(cartridge_metadata.detected_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_light_sensor());
    assert!(!cartridge_metadata.provisioned_gyro_sensor());
    assert!(!cartridge_metadata.provisioned_rumble());
    assert!(!cartridge_metadata.provisioned_tilt_sensor());
    assert!(cartridge_metadata.required_hardware_features().is_empty());
    assert!(machine.cartridge_detected_rtc_gpio().unwrap());
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(!cartridge_hardware_state.provisioned_rtc_gpio());
    assert!(cartridge_hardware_state.eeprom_state().is_some());
}

#[test]
fn title_overrides_provision_boktai_light_sensor_hardware() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"U3IE", None);

    let (mut machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Eeprom));
    assert!(!cartridge_metadata.detected_rtc_backed_gpio());
    assert!(cartridge_metadata.provisioned_rtc_backed_gpio());
    assert!(cartridge_metadata.provisioned_light_sensor());
    assert!(!cartridge_metadata.provisioned_gyro_sensor());
    assert!(!cartridge_metadata.provisioned_rumble());
    assert!(!cartridge_metadata.provisioned_tilt_sensor());
    assert_eq!(
        cartridge_metadata.required_hardware_features(),
        [
            GbaCartridgeHardwareFeature::RtcBackedGpio,
            GbaCartridgeHardwareFeature::LightSensor
        ]
    );
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_rtc_gpio());
    assert!(cartridge_hardware_state.provisioned_light_sensor());
    machine.set_cartridge_light_sensor_luminance_level(3).unwrap();
}

#[test]
fn title_overrides_provision_tilt_sensor_hardware() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"KYGE", None);

    let (mut machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Eeprom));
    assert!(!cartridge_metadata.detected_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_light_sensor());
    assert!(!cartridge_metadata.provisioned_gyro_sensor());
    assert!(!cartridge_metadata.provisioned_rumble());
    assert!(cartridge_metadata.provisioned_tilt_sensor());
    assert_eq!(cartridge_metadata.required_hardware_features(), [GbaCartridgeHardwareFeature::TiltSensor]);
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_tilt_sensor());
    machine
        .set_cartridge_tilt_sensor_sample_levels(0x0345, 0x0678)
        .unwrap();
}

#[test]
fn title_overrides_provision_rumble_hardware() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"V49E", None);

    let (machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Sram));
    assert!(!cartridge_metadata.detected_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_light_sensor());
    assert!(!cartridge_metadata.provisioned_gyro_sensor());
    assert!(cartridge_metadata.provisioned_rumble());
    assert!(!cartridge_metadata.provisioned_tilt_sensor());
    assert_eq!(cartridge_metadata.required_hardware_features(), [GbaCartridgeHardwareFeature::Rumble]);
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_rumble());
    assert!(!cartridge_hardware_state.rumble_active());
}

#[test]
fn title_overrides_provision_e_reader_hardware() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"PSAE", None);

    let (machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Flash1M));
    assert!(!cartridge_metadata.detected_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_rtc_backed_gpio());
    assert!(cartridge_metadata.provisioned_e_reader());
    assert_eq!(cartridge_metadata.queued_e_reader_scan_card_count(), 0);
    assert!(!cartridge_metadata.provisioned_light_sensor());
    assert!(!cartridge_metadata.provisioned_gyro_sensor());
    assert!(!cartridge_metadata.provisioned_rumble());
    assert!(!cartridge_metadata.provisioned_tilt_sensor());
    assert_eq!(cartridge_metadata.required_hardware_features(), [GbaCartridgeHardwareFeature::EReader]);
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());
}

#[test]
fn inspect_cartridge_media_reports_override_provisioned_metadata_without_booting_a_machine() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"U3IE", None);

    let cartridge_metadata = GbaProgramLoader::inspect_cartridge_media(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

    assert_eq!(cartridge_metadata.header().game_title_text(), "TEST GAME");
    assert_eq!(cartridge_metadata.header().game_code_text(), "U3IE");
    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Eeprom));
    assert!(cartridge_metadata.provisioned_rtc_backed_gpio());
    assert!(cartridge_metadata.provisioned_light_sensor());
    assert_eq!(
        cartridge_metadata.required_hardware_features(),
        [
            GbaCartridgeHardwareFeature::RtcBackedGpio,
            GbaCartridgeHardwareFeature::LightSensor
        ]
    );
}

#[test]
fn inspect_cartridge_media_includes_loaded_save_bytes_and_queued_e_reader_scan_card_count() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"PSAE", None);
    let cartridge_save_bytes = vec![0xFF; 0x0002_0000];
    let first_scan_card_bytes = [0x34, 0x12, 0x78, 0x56];
    let second_scan_card_bytes = [0xBC, 0x9A];
    let queued_e_reader_scan_card_bytes = [&first_scan_card_bytes[..], &second_scan_card_bytes[..]];

    let cartridge_metadata = GbaProgramLoader::inspect_cartridge_media(
        GbaProgramLoadRequest::new()
            .with_cartridge_rom_bytes(&cartridge_rom_bytes)
            .with_cartridge_save_bytes(&cartridge_save_bytes)
            .with_queued_e_reader_scan_card_bytes(&queued_e_reader_scan_card_bytes),
    )
    .unwrap();

    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Flash1M));
    assert!(cartridge_metadata.provisioned_e_reader());
    assert_eq!(cartridge_metadata.loaded_save_byte_count(), Some(0x0002_0000));
    assert_eq!(cartridge_metadata.queued_e_reader_scan_card_count(), 2);
}

#[test]
fn inspect_cartridge_media_rejects_requests_without_a_cartridge_rom() {
    let inspection_error = GbaProgramLoader::inspect_cartridge_media(GbaProgramLoadRequest::new()).unwrap_err();

    assert_eq!(
        inspection_error.message(),
        "gba program loader cartridge inspection requires cartridge ROM media in the same load request"
    );
}

#[test]
fn preloads_queued_e_reader_scan_cards_for_override_provisioned_titles() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"PSAE", None);
    let first_scan_card_bytes = [0x34, 0x12, 0x78, 0x56];
    let second_scan_card_bytes = [0xBC, 0x9A];
    let queued_e_reader_scan_card_bytes = [&first_scan_card_bytes[..], &second_scan_card_bytes[..]];

    let (machine, load_report) = GbaProgramLoader::load_machine(
        GbaProgramLoadRequest::new()
            .with_cartridge_rom_bytes(&cartridge_rom_bytes)
            .with_queued_e_reader_scan_card_bytes(&queued_e_reader_scan_card_bytes),
    )
    .unwrap();

    assert!(load_report.cartridge_metadata().unwrap().provisioned_e_reader());
    assert_eq!(
        load_report
            .cartridge_metadata()
            .unwrap()
            .queued_e_reader_scan_card_count(),
        2
    );
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 2);
}

#[test]
fn title_overrides_provision_mixed_gyro_and_rumble_hardware() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"RZWE", None);

    let (mut machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Sram));
    assert!(!cartridge_metadata.detected_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_rtc_backed_gpio());
    assert!(!cartridge_metadata.provisioned_light_sensor());
    assert!(cartridge_metadata.provisioned_gyro_sensor());
    assert!(cartridge_metadata.provisioned_rumble());
    assert!(!cartridge_metadata.provisioned_tilt_sensor());
    assert_eq!(
        cartridge_metadata.required_hardware_features(),
        [
            GbaCartridgeHardwareFeature::Rumble,
            GbaCartridgeHardwareFeature::GyroSensor
        ]
    );
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(!cartridge_hardware_state.provisioned_rtc_gpio());
    assert!(cartridge_hardware_state.provisioned_gyro_sensor());
    assert!(cartridge_hardware_state.provisioned_rumble());
    machine.set_cartridge_gyro_sensor_sample(0x0ABC).unwrap();
}

#[test]
fn classic_nes_game_codes_provision_eeprom_without_disturbing_rom_mirroring() {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0010_0000, *b"FMBE", None);

    let (machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(cartridge_metadata.detected_save_type(), None);
    assert_eq!(cartridge_metadata.provisioned_save_type(), Some(GbaCartridgeSaveType::Eeprom));
    assert_eq!(cartridge_metadata.pristine_rom_byte_count(), 0x0010_0000);
    assert_eq!(cartridge_metadata.visible_rom_byte_count(), 0x0040_0000);
    assert_eq!(machine.cartridge_provisioned_save_type().unwrap(), Some(GbaCartridgeSaveType::Eeprom));
    assert_eq!(machine.cartridge_save_bytes().unwrap(), Some(vec![0xFF; 0x0000_0200]));
}

fn build_test_cartridge_rom(
    rom_byte_count: usize,
    save_signature: Option<(usize, &[u8])>,
) -> Vec<u8> {
    build_test_cartridge_rom_with_game_code(rom_byte_count, *b"ABCE", save_signature)
}

fn build_test_cartridge_rom_with_game_code(
    rom_byte_count: usize,
    game_code: [u8; 4],
    save_signature: Option<(usize, &[u8])>,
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
    if let Some((signature_offset, signature_bytes)) = save_signature {
        rom_bytes[signature_offset..signature_offset + signature_bytes.len()].copy_from_slice(signature_bytes);
    }

    rom_bytes
}

#[test]
fn loads_cartridge_from_a_reusable_rom_load_plan() {
    let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, Some((0x0100, b"SRAM_V")));
    let rom_load_plan = GbaCartridgeRomLoadPlan::from_rom_bytes(&cartridge_rom_bytes).unwrap();

    let (machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_load_plan(&rom_load_plan)).unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(load_report.boot_path(), GbaMachineBootPath::SkipBios);
    assert_eq!(cartridge_metadata.detected_save_type(), Some(GbaCartridgeSaveType::Sram));
    assert_eq!(cartridge_metadata.pristine_rom_byte_count(), 0x0002_0000);
    assert_eq!(machine.cartridge_detected_save_type().unwrap(), Some(GbaCartridgeSaveType::Sram));
}

#[test]
fn loads_cartridge_from_a_reusable_rom_load_plan_with_carried_static_prepared_image_identity() {
    let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, Some((0x0100, b"SRAM_V")));
    let rom_load_plan = GbaCartridgeRomLoadPlan::from_rom_bytes(&cartridge_rom_bytes).unwrap();
    let static_prepared_image_identity = GbaMachineArm7tdmiStaticPreparedImageIdentity::from_visible_rom_bytes(rom_load_plan.visible_rom_bytes());

    let (machine, load_report) = GbaProgramLoader::load_machine(
        GbaProgramLoadRequest::new().with_cartridge_rom_load_plan_and_static_prepared_image_identity(&rom_load_plan, static_prepared_image_identity),
    )
    .unwrap();
    let cartridge_metadata = load_report.cartridge_metadata().unwrap();

    assert_eq!(load_report.boot_path(), GbaMachineBootPath::SkipBios);
    assert_eq!(cartridge_metadata.detected_save_type(), Some(GbaCartridgeSaveType::Sram));
    assert_eq!(machine.static_arm7tdmi_prepared_image_identity(), Some(static_prepared_image_identity));
}
