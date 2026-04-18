use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_gba_loader::GbaProgramLoadRequest;
use emulation_gba_machine::{GbaMachine, GbaMachineBootPath};
use emulation_session_orchestrator::{GbaLinkedSession, GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest, GbaLinkedSessionJoybusHostCommandRequest};
use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId};

use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest, HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest,
    HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand, HeadlessGbaLinkedSessionServicedJoybusCommand,
};
use crate::headless_gba_linked_session_program_load_files::{HeadlessGbaLinkedSessionProgramLoadFiles, HeadlessOwnedGbaProgramLoadRequest};
use crate::headless_gba_test_media::{
    build_boktai_test_cartridge_rom, build_branch_to_self_multiboot_payload, build_e_reader_test_cartridge_rom, build_gyro_test_cartridge_rom,
    build_pending_joybus_host_transfer_multiboot_payload, build_test_cartridge_rom, build_tilt_test_cartridge_rom,
};

use super::HeadlessGbaLinkedSessionDriver;

const GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * 160;
const GBA_NEXT_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * (68 + 160);

#[test]
fn from_program_load_requests_builds_a_driver_from_explicit_multiboot_media() {
    std::thread::Builder::new()
        .name("app-headless-gba-load-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(89);
            let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
            let mut driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(
                session_id,
                &[GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)],
            )
            .unwrap();

            assert_eq!(
                driver
                    .linked_session()
                    .topology_summary()
                    .console_handles()
                    .len(),
                1
            );
            assert_eq!(
                driver.linked_session().topology_summary().console_handles()[0],
                ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
            );
            assert_eq!(
                driver
                    .linked_session()
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .connected_device_count(),
                0
            );
            assert_eq!(
                driver
                    .current_machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::Multiboot
            );
            assert!(
                driver
                    .current_machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .is_none()
            );

            driver
                .step_machine_until_executed_arm7tdmi_instruction_count(0, 1)
                .unwrap();
            assert_eq!(
                driver
                    .linked_session()
                    .machine(0)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(0)
                    .unwrap(),
                1
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_machine_until_executed_arm7tdmi_instruction_count_queues_completed_frames_seen_while_bootstrapping() {
    std::thread::Builder::new()
        .name("app-headless-gba-bootstrap-frame-publication-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(116);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

            driver
                .step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT - 1)
                .unwrap();
            driver
                .load_machine_program(
                    1,
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&0xE3A0_0001u32.to_le_bytes()),
                )
                .unwrap();

            driver
                .step_machine_until_executed_arm7tdmi_instruction_count(1, 1)
                .unwrap();

            let queued_publications = driver.drain_completed_frame_publications();

            assert_eq!(queued_publications.len(), 1);
            assert_eq!(
                queued_publications[0].console_handle(),
                ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
            );
            assert!(driver.drain_completed_frame_publications().is_empty());
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn from_optional_program_load_requests_builds_a_mixed_driver_with_blank_consoles() {
    std::thread::Builder::new()
        .name("app-headless-gba-mixed-load-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(90);
            let bios_bytes = vec![0u8; 0x0000_4000];
            let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
            let driver = HeadlessGbaLinkedSessionDriver::from_optional_program_load_requests(
                session_id,
                &[
                    Some(GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes)),
                    None,
                    Some(GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)),
                ],
            )
            .unwrap();

            assert_eq!(
                driver
                    .linked_session()
                    .topology_summary()
                    .console_handles()
                    .len(),
                3
            );
            assert_eq!(
                driver
                    .linked_session()
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .connected_device_count(),
                2
            );
            assert_eq!(
                driver
                    .linked_session()
                    .machine(1)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .connected_device_count(),
                2
            );
            assert_eq!(
                driver
                    .current_machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::Bios
            );
            assert!(driver.current_machine_load_report(1).unwrap().is_none());
            assert_eq!(
                driver
                    .current_machine_load_report(2)
                    .unwrap()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::Multiboot
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn from_machine_count_and_optional_program_load_requests_builds_trailing_blank_consoles() {
    std::thread::Builder::new()
        .name("app-headless-gba-padded-load-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(108);
            let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
            let driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_optional_program_load_requests(
                session_id,
                3,
                &[Some(
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes),
                )],
            )
            .unwrap();

            assert_eq!(
                driver
                    .linked_session()
                    .topology_summary()
                    .console_handles()
                    .len(),
                3
            );
            assert_eq!(
                driver
                    .current_machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::Multiboot
            );
            assert!(driver.current_machine_load_report(1).unwrap().is_none());
            assert!(driver.current_machine_load_report(2).unwrap().is_none());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn from_machine_count_and_owned_program_load_requests_builds_trailing_blank_consoles() {
    std::thread::Builder::new()
        .name("app-headless-gba-owned-padded-load-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(109);
            let driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                3,
                &[Some(
                    HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(0xE3A0_0001u32.to_le_bytes().to_vec()),
                )],
            )
            .unwrap();

            assert_eq!(
                driver
                    .linked_session()
                    .topology_summary()
                    .console_handles()
                    .len(),
                3
            );
            assert_eq!(
                driver
                    .current_machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::Multiboot
            );
            assert!(driver.current_machine_load_report(1).unwrap().is_none());
            assert!(driver.current_machine_load_report(2).unwrap().is_none());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn from_machine_count_and_owned_program_load_requests_preloads_queued_e_reader_scan_cards_for_override_titles() {
    std::thread::Builder::new()
        .name("app-headless-gba-owned-e-reader-load-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(128);
            let temporary_directory = create_temporary_media_directory("driver-owned-e-reader-load");
            let cartridge_rom_file_path = temporary_directory.join("ereader.gba");
            let first_scan_card_file_path = temporary_directory.join("card-0.raw");
            let second_scan_card_file_path = temporary_directory.join("card-1.raw");
            let cartridge_rom_bytes = build_e_reader_test_cartridge_rom(0x0002_0000);
            let first_scan_card_bytes = vec![0x12, 0x34, 0x56];
            let second_scan_card_bytes = vec![0x78, 0x9A];

            fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();
            fs::write(&first_scan_card_file_path, &first_scan_card_bytes).unwrap();
            fs::write(&second_scan_card_file_path, &second_scan_card_bytes).unwrap();

            let owned_program_load_requests = HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_cartridge_rom_file_path(0, cartridge_rom_file_path.display().to_string())
                .unwrap()
                .with_e_reader_scan_card_file_path(0, first_scan_card_file_path.display().to_string())
                .unwrap()
                .with_e_reader_scan_card_file_path(0, second_scan_card_file_path.display().to_string())
                .unwrap()
                .load_program_request_slots(1)
                .unwrap();
            let driver =
                HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(session_id, 1, &owned_program_load_requests).unwrap();

            assert_eq!(
                driver
                    .current_machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::SkipBios
            );
            let cartridge_hardware_state = driver
                .linked_session()
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(cartridge_hardware_state.provisioned_e_reader());
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 2);

            fs::remove_dir_all(&temporary_directory).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn from_linked_session_preserves_preloaded_machine_load_reports() {
    std::thread::Builder::new()
        .name("app-headless-gba-direct-driver-load-report-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(129);
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
            let mut machine = GbaMachine::new().unwrap();
            machine.load_cartridge_rom_bytes(&cartridge_rom_bytes).unwrap();

            let driver = HeadlessGbaLinkedSessionDriver::from_linked_session(GbaLinkedSession::from_machines(session_id, vec![machine]).unwrap());

            let load_report = driver.current_machine_load_report(0).unwrap().unwrap();

            assert_eq!(load_report.boot_path(), GbaMachineBootPath::SkipBios);
            assert_eq!(
                load_report
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_code_text(),
                "ABCE"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn load_machine_program_replaces_only_the_requested_console_and_discards_stale_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-load-machine-program-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(111);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 2);
            assert!(driver.current_machine_load_report(0).unwrap().is_none());

            let load_report = driver
                .load_machine_program(
                    1,
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&build_branch_to_self_multiboot_payload()),
                )
                .unwrap();

            assert_eq!(load_report.boot_path(), GbaMachineBootPath::Multiboot);
            assert!(driver.current_machine_load_report(0).unwrap().is_none());
            assert_eq!(
                driver
                    .current_machine_load_report(1)
                    .unwrap()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::Multiboot
            );
            assert_eq!(
                driver
                    .linked_session()
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .connected_device_count(),
                1
            );
            assert_eq!(
                driver
                    .linked_session()
                    .machine(1)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .connected_device_count(),
                1
            );
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn clear_machine_program_discards_existing_load_state_and_stale_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-clear-machine-program-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(112);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
            let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
            cartridge_rom_bytes.extend_from_slice(b"EEPROM_V");
            let cartridge_save_bytes = vec![0xA5; 0x200];

            driver
                .load_machine_program(
                    0,
                    GbaProgramLoadRequest::new()
                        .with_cartridge_rom_bytes(&cartridge_rom_bytes)
                        .with_cartridge_save_bytes(&cartridge_save_bytes),
                )
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.cartridge_save_bytes(0).unwrap().as_deref(), Some(cartridge_save_bytes.as_slice()));
            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            driver.clear_machine_program(0).unwrap();

            assert!(driver.current_machine_load_report(0).unwrap().is_none());
            assert!(driver.cartridge_save_bytes(0).unwrap().is_none());
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_machine_cartridge_e_reader_scan_enabled_discards_stale_completed_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-e-reader-hardware-publication-reset-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(131);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

            driver
                .load_machine_program(
                    0,
                    GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&build_e_reader_test_cartridge_rom(0x0002_0000)),
                )
                .unwrap();
            driver
                .update_machine_cartridge_state(0, None, &[&[0x12, 0x34]])
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            driver
                .set_machine_cartridge_e_reader_scan_enabled(0, true)
                .unwrap();

            let cartridge_hardware_state = driver
                .linked_session()
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(cartridge_hardware_state.e_reader_scan_enabled());
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn update_machine_cartridge_state_discards_stale_completed_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-cartridge-update-publication-reset-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(136);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

            driver
                .load_machine_program(
                    0,
                    GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&build_e_reader_test_cartridge_rom(0x0002_0000)),
                )
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            driver
                .update_machine_cartridge_state(0, None, &[&[0x12, 0x34]])
                .unwrap();

            let cartridge_hardware_state = driver
                .linked_session()
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 1);
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_machine_cartridge_light_sensor_luminance_level_discards_stale_completed_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-light-sensor-hardware-publication-reset-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(132);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

            driver
                .load_machine_program(
                    0,
                    GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&build_boktai_test_cartridge_rom(0x0002_0000)),
                )
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            driver
                .set_machine_cartridge_light_sensor_luminance_level(0, 3)
                .unwrap();

            let cartridge_hardware_state = driver
                .linked_session()
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(cartridge_hardware_state.light_sensor_luminance_level(), Some(3));
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_machine_cartridge_gyro_sensor_sample_discards_stale_completed_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-gyro-sensor-hardware-publication-reset-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(137);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

            driver
                .load_machine_program(
                    0,
                    GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&build_gyro_test_cartridge_rom(0x0002_0000)),
                )
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            driver
                .set_machine_cartridge_gyro_sensor_sample(0, 0x0ABC)
                .unwrap();

            let cartridge_hardware_state = driver
                .linked_session()
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(cartridge_hardware_state.gyro_sensor_sample(), Some(0x0ABC));
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_machine_cartridge_tilt_sensor_sample_levels_discards_stale_completed_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-tilt-sensor-hardware-publication-reset-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(138);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

            driver
                .load_machine_program(
                    0,
                    GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&build_tilt_test_cartridge_rom(0x0002_0000)),
                )
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            driver
                .set_machine_cartridge_tilt_sensor_sample_levels(0, 0x0345, 0x0678)
                .unwrap();

            let cartridge_hardware_state = driver
                .linked_session()
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(cartridge_hardware_state.tilt_sensor_sample_levels(), Some((0x0345, 0x0678)));
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_machine_cartridge_e_reader_scan_height_discards_stale_completed_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-e-reader-height-publication-reset-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(139);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

            driver
                .load_machine_program(
                    0,
                    GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&build_e_reader_test_cartridge_rom(0x0002_0000)),
                )
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            driver
                .set_machine_cartridge_e_reader_scan_height(0, 14)
                .unwrap();

            let cartridge_hardware_state = driver
                .linked_session()
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(cartridge_hardware_state.e_reader_configured_scan_height(), 14);
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn advance_machine_cartridge_e_reader_scanline_discards_stale_completed_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-e-reader-advance-publication-reset-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(140);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

            driver
                .load_machine_program(
                    0,
                    GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&build_e_reader_test_cartridge_rom(0x0002_0000)),
                )
                .unwrap();
            driver
                .update_machine_cartridge_state(0, None, &[&[0x12, 0x34]])
                .unwrap();
            driver.set_machine_cartridge_e_reader_scan_height(0, 2).unwrap();
            driver
                .set_machine_cartridge_e_reader_scan_enabled(0, true)
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            driver.advance_machine_cartridge_e_reader_scanline(0).unwrap();

            let cartridge_hardware_state = driver
                .linked_session()
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(cartridge_hardware_state.e_reader_scan_enabled());
            assert_eq!(cartridge_hardware_state.e_reader_scan_y(), 1);
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn reset_machine_cartridge_e_reader_discards_stale_completed_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-e-reader-reset-publication-reset-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(141);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

            driver
                .load_machine_program(
                    0,
                    GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&build_e_reader_test_cartridge_rom(0x0002_0000)),
                )
                .unwrap();
            driver
                .update_machine_cartridge_state(0, None, &[&[0x12, 0x34]])
                .unwrap();
            driver.set_machine_cartridge_e_reader_scan_height(0, 2).unwrap();
            driver
                .set_machine_cartridge_e_reader_scan_enabled(0, true)
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            driver.reset_machine_cartridge_e_reader(0).unwrap();

            let cartridge_hardware_state = driver
                .linked_session()
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(!cartridge_hardware_state.e_reader_scan_enabled());
            assert_eq!(cartridge_hardware_state.e_reader_configured_scan_height(), 2);
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_execution_diagnostics_enabled_disables_reports_even_after_program_replacement() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-diagnostic-toggle-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(130);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

            driver
                .load_machine_program(
                    0,
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&build_branch_to_self_multiboot_payload()),
                )
                .unwrap();
            driver.set_execution_diagnostics_enabled(false).unwrap();
            driver
                .step_machine_until_executed_arm7tdmi_instruction_count(0, 1)
                .unwrap();

            let machine = driver.linked_session().machine(0).unwrap();
            assert!(machine.execution_diagnostic_report().is_none());
            assert!(
                machine
                    .recent_hle_software_interrupt_state()
                    .unwrap()
                    .entries()
                    .is_empty()
            );

            driver.clear_machine_program(0).unwrap();
            driver
                .load_machine_program(
                    0,
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&build_branch_to_self_multiboot_payload()),
                )
                .unwrap();
            driver
                .step_machine_until_executed_arm7tdmi_instruction_count(0, 1)
                .unwrap();

            let reloaded_machine = driver.linked_session().machine(0).unwrap();
            assert!(reloaded_machine.execution_diagnostic_report().is_none());
            assert!(
                reloaded_machine
                    .recent_hle_software_interrupt_state()
                    .unwrap()
                    .entries()
                    .is_empty()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_pressed_keys_routes_to_the_requested_console_only() {
    let session_id = SessionId(96);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

    driver.write_key_control_for_test(1, 0x4000 | 0x0001).unwrap();

    assert!(!driver.set_pressed_keys(0, 0x0001).unwrap());
    assert!(driver.set_pressed_keys(1, 0x0001).unwrap());
}

#[test]
fn set_pressed_keys_discards_stale_completed_frame_publications() {
    let session_id = SessionId(132);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

    driver.write_key_control_for_test(0, 0x4000 | 0x0001).unwrap();
    driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

    assert_eq!(driver.queued_completed_frame_publication_count(), 1);
    assert!(driver.set_pressed_keys(0, 0x0001).unwrap());
    assert_eq!(driver.queued_completed_frame_publication_count(), 0);
    assert!(driver.drain_completed_frame_publications().is_empty());
}

#[test]
fn step_queues_completed_frame_publications_until_the_owner_drains_them() {
    let session_id = SessionId(81);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

    let first_step_report = driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();
    let second_step_report = driver.step(GBA_NEXT_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

    assert!(!first_step_report.blocked_on_joybus_host_work());
    assert_eq!(first_step_report.completed_frame_publication_count(), 2);
    assert_eq!(first_step_report.machine_step_outcome_count(), 2);
    assert_eq!(first_step_report.pending_joybus_host_command_request_count(), 0);
    assert!(
        first_step_report
            .pending_joybus_host_command_requests()
            .is_empty()
    );
    assert!(!second_step_report.blocked_on_joybus_host_work());
    assert_eq!(second_step_report.completed_frame_publication_count(), 2);
    assert_eq!(second_step_report.machine_step_outcome_count(), 2);
    assert_eq!(second_step_report.pending_joybus_host_command_request_count(), 0);
    assert!(
        second_step_report
            .pending_joybus_host_command_requests()
            .is_empty()
    );
    assert_eq!(driver.queued_completed_frame_publication_count(), 4);

    let publications = driver.drain_completed_frame_publications();

    assert_eq!(publications.len(), 4);
    assert_eq!(publications[0].console_handle(), ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance));
    assert_eq!(publications[1].console_handle(), ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance));
    assert_eq!(publications[0].completed_frame_handoff_count(), 1);
    assert_eq!(publications[1].completed_frame_handoff_count(), 1);
    assert_eq!(publications[0].completed_frame().frame_index().0, 0);
    assert_eq!(publications[1].completed_frame().frame_index().0, 0);
    assert_eq!(publications[2].completed_frame().frame_index().0, 1);
    assert_eq!(publications[3].completed_frame().frame_index().0, 1);
    assert_eq!(
        publications[0]
            .completed_frame()
            .visible_frame()
            .captured_scanline_count(),
        160
    );
    assert_eq!(
        publications[0]
            .completed_frame()
            .visible_frame()
            .color(0, 0)
            .unwrap()
            .raw_value(),
        0x7FFF
    );
    assert!(driver.drain_completed_frame_publications().is_empty());
    assert_eq!(driver.queued_completed_frame_publication_count(), 0);
}

#[test]
fn step_reports_pending_joybus_host_work_without_queuing_completed_frames() {
    let session_id = SessionId(82);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0000, 0x0000, 0x1122_3344)
        .unwrap();

    let step_report = driver.step(0).unwrap();
    let pending_requests = driver
        .linked_session()
        .pending_joybus_host_command_requests()
        .unwrap();

    assert!(step_report.blocked_on_joybus_host_work());
    assert_eq!(step_report.completed_frame_publication_count(), 0);
    assert_eq!(step_report.machine_step_outcome_count(), 0);
    assert_eq!(step_report.pending_joybus_host_command_request_count(), 1);
    assert_eq!(
        step_report.pending_joybus_host_command_requests(),
        pending_requests.iter().copied().collect::<Vec<_>>().as_slice()
    );
    assert_eq!(pending_requests.len(), 1);
    assert_eq!(
        expect_game_boy_player_blocked_request(step_report.pending_joybus_host_command_requests()[0]).console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        expect_game_boy_player_blocked_request(step_report.pending_joybus_host_command_requests()[0]).console_index(),
        0
    );
    assert!(driver.drain_completed_frame_publications().is_empty());
    assert_eq!(driver.queued_completed_frame_publication_count(), 0);
}

#[test]
fn wait_until_pending_joybus_host_command_requests_queues_completed_frames_seen_while_waiting() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-wait-pending-joybus-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(115);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

            driver
                .step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT - 1)
                .unwrap();
            driver
                .load_machine_program(
                    1,
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&build_pending_joybus_host_transfer_multiboot_payload(0x1122_3344)),
                )
                .unwrap();

            let pending_requests = driver
                .wait_until_pending_joybus_host_command_requests()
                .unwrap();
            let queued_publications = driver.drain_completed_frame_publications();

            assert_eq!(pending_requests.completed_frame_publication_count(), 1);
            assert_eq!(pending_requests.pending_joybus_host_command_request_count(), 1);
            assert_eq!(
                expect_game_boy_player_blocked_request(pending_requests.pending_joybus_host_command_requests()[0])
                    .pending_command()
                    .joybus_transmit_data(),
                0x1122_3344
            );
            assert_eq!(queued_publications.len(), 1);
            assert_eq!(
                queued_publications[0].console_handle(),
                ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
            );
            assert!(driver.drain_completed_frame_publications().is_empty());
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn wait_for_and_service_pending_joybus_host_command_batch_services_media_driven_host_work_without_losing_waited_frames() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-wait-service-pending-joybus-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(117);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

            driver
                .step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT - 1)
                .unwrap();
            driver
                .load_machine_program(
                    1,
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&build_pending_joybus_host_transfer_multiboot_payload(0x1122_3344)),
                )
                .unwrap();

            let blocked_batch = driver
                .wait_for_and_service_pending_joybus_host_command_batch()
                .unwrap();
            let queued_publications = driver.drain_completed_frame_publications();
            let follow_up_step_report = driver.step(0).unwrap();

            assert_eq!(blocked_batch.pending_joybus_host_command_requests().len(), 1);
            assert_eq!(
                expect_game_boy_player_blocked_request(blocked_batch.pending_joybus_host_command_requests()[0])
                    .pending_command()
                    .joybus_transmit_data(),
                0x1122_3344
            );
            assert_eq!(blocked_batch.serviced_joybus_commands().len(), 1);
            assert_eq!(
                expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).response(),
                GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: 0x1122_3344,
                    status: 0x38,
                }
            );
            assert_eq!(queued_publications.len(), 1);
            assert_eq!(
                queued_publications[0].console_handle(),
                ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
            );
            assert!(!follow_up_step_report.blocked_on_joybus_host_work());
            assert!(
                driver
                    .linked_session()
                    .pending_joybus_host_command_requests()
                    .unwrap()
                    .is_empty()
            );
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn wait_for_and_service_pending_joybus_host_command_batch_discards_stale_completed_frame_publications_before_servicing_pending_host_work() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-wait-service-stale-frame-reset-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(136);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

            driver
                .load_machine_program(
                    0,
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&build_branch_to_self_multiboot_payload()),
                )
                .unwrap();
            driver
                .load_machine_program(
                    1,
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&build_pending_joybus_host_transfer_multiboot_payload(0x1122_3344)),
                )
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert!(driver.queued_completed_frame_publication_count() > 0);

            let blocked_batch = driver
                .wait_for_and_service_pending_joybus_host_command_batch()
                .unwrap();

            assert_eq!(blocked_batch.pending_joybus_host_command_requests().len(), 1);
            assert_eq!(blocked_batch.serviced_joybus_commands().len(), 1);
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn prime_game_boy_player_joybus_mode_rejects_rewriting_pending_host_work() {
    let session_id = SessionId(113);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0000, 0x0000, 0x1122_3344)
        .unwrap();

    let mode_error = driver
        .prime_game_boy_player_joybus_mode(0, 0x0040, 0x0030)
        .unwrap_err();
    let joybus_state = driver
        .linked_session()
        .machine(0)
        .unwrap()
        .serial_port_state()
        .unwrap();

    assert_eq!(
        mode_error.message(),
        "gba linked session cannot rewrite Game Boy Player JoyBus mode for console 0 while pending JoyBus host command Transfer remains blocked"
    );
    assert_eq!(
        driver
            .linked_session()
            .pending_joybus_host_command_requests()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(joybus_state.joybus_control(), 0x0000);
    assert_eq!(joybus_state.joybus_status(), 0x0008);
    assert_eq!(joybus_state.joybus_transmit_data(), 0x1122_3344);
}

#[test]
fn prime_game_boy_player_joybus_mode_discards_stale_completed_frame_publications() {
    let session_id = SessionId(133);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

    driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

    assert_eq!(driver.queued_completed_frame_publication_count(), 1);
    driver
        .prime_game_boy_player_joybus_mode(0, 0x0040, 0x0030)
        .unwrap();

    let joybus_state = driver
        .linked_session()
        .machine(0)
        .unwrap()
        .serial_port_state()
        .unwrap();

    assert_eq!(joybus_state.joybus_control(), 0x0040);
    assert_eq!(joybus_state.joybus_status(), 0x0030);
    assert_eq!(driver.queued_completed_frame_publication_count(), 0);
    assert!(driver.drain_completed_frame_publications().is_empty());
}

#[test]
fn prime_game_boy_player_joybus_host_transfer_request_rejects_overwriting_pending_host_work() {
    let session_id = SessionId(114);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
        .unwrap();

    let transfer_error = driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x5566_7788)
        .unwrap_err();
    let joybus_state = driver
        .linked_session()
        .machine(0)
        .unwrap()
        .serial_port_state()
        .unwrap();

    assert_eq!(
        transfer_error.message(),
        "gba linked session cannot replace Game Boy Player JoyBus host work for console 0 while pending JoyBus host command Transfer remains blocked"
    );
    assert_eq!(
        driver
            .linked_session()
            .pending_joybus_host_command_requests()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(joybus_state.joybus_control(), 0x0040);
    assert_eq!(joybus_state.joybus_status(), 0x0038);
    assert_eq!(joybus_state.joybus_transmit_data(), 0x1122_3344);
}

#[test]
fn prime_game_boy_player_joybus_host_transfer_request_discards_stale_completed_frame_publications() {
    let session_id = SessionId(134);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

    driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

    assert_eq!(driver.queued_completed_frame_publication_count(), 1);
    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
        .unwrap();

    let joybus_state = driver
        .linked_session()
        .machine(0)
        .unwrap()
        .serial_port_state()
        .unwrap();

    assert_eq!(joybus_state.joybus_control(), 0x0040);
    assert_eq!(joybus_state.joybus_status(), 0x0038);
    assert_eq!(joybus_state.joybus_transmit_data(), 0x1122_3344);
    assert_eq!(driver.queued_completed_frame_publication_count(), 0);
    assert!(driver.drain_completed_frame_publications().is_empty());
}

#[test]
fn execute_joybus_command_packet_routes_direct_packet_work_through_the_session() {
    let session_id = SessionId(110);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

    driver
        .prime_game_boy_player_joybus_mode(1, 0x0040, 0x0000)
        .unwrap();

    let (encoded_command, command_len) = emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 }.encode();
    let (encoded_response, response_len) = driver
        .execute_joybus_command_packet(1, &encoded_command[..command_len])
        .unwrap();
    let step_report = driver.step(0).unwrap();

    assert_eq!(&encoded_response[..response_len], &[0x02]);
    assert!(!step_report.blocked_on_joybus_host_work());
    assert_eq!(step_report.machine_step_outcome_count(), 2);
    assert!(
        driver
            .linked_session()
            .pending_joybus_host_command_requests()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn execute_joybus_command_packet_discards_stale_completed_frame_publications() {
    let session_id = SessionId(135);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

    driver
        .prime_game_boy_player_joybus_mode(0, 0x0040, 0x0000)
        .unwrap();
    driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

    assert_eq!(driver.queued_completed_frame_publication_count(), 1);

    let (encoded_command, command_len) = GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 }.encode();
    let (encoded_response, response_len) = driver
        .execute_joybus_command_packet(0, &encoded_command[..command_len])
        .unwrap();

    assert_eq!(&encoded_response[..response_len], &[0x02]);
    assert_eq!(driver.queued_completed_frame_publication_count(), 0);
    assert!(driver.drain_completed_frame_publications().is_empty());
}

#[test]
fn execute_joybus_command_packet_allows_non_transfer_packets_while_transfer_host_work_remains_blocked() {
    let session_id = SessionId(130);

    for command in [
        GbaGameBoyPlayerJoybusCommand::Reset,
        GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x5566_7788 },
    ] {
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

        driver
            .prime_game_boy_player_joybus_host_transfer_request(1, 0x0000, 0x0000, 0x1122_3344)
            .unwrap();

        let (encoded_command, command_len) = command.encode();
        let (encoded_response, response_len) = driver
            .execute_joybus_command_packet(1, &encoded_command[..command_len])
            .unwrap();
        let step_report = driver.step(0).unwrap();
        let blocked_batch = driver.service_blocked_joybus_host_work(&step_report).unwrap();
        let follow_up_step_report = driver.step(0).unwrap();

        let (expected_response, expected_pending_status, expected_serviced_response) = match command {
            GbaGameBoyPlayerJoybusCommand::Reset => (
                GbaGameBoyPlayerJoybusResponse::Status { status: 0x08 },
                0x0008,
                GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: 0x1122_3344,
                    status: 0x08,
                },
            ),
            GbaGameBoyPlayerJoybusCommand::Receive { .. } => (
                GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status: 0x0A },
                0x000A,
                GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: 0x1122_3344,
                    status: 0x0A,
                },
            ),
            GbaGameBoyPlayerJoybusCommand::Poll | GbaGameBoyPlayerJoybusCommand::Transfer => {
                panic!("expected a non-transfer direct JoyBus command")
            }
        };

        assert_eq!(
            GbaGameBoyPlayerJoybusResponse::decode(command, &encoded_response[..response_len]).unwrap(),
            expected_response
        );
        assert!(step_report.blocked_on_joybus_host_work());
        assert_eq!(step_report.pending_joybus_host_command_request_count(), 1);
        assert_eq!(
            expect_game_boy_player_blocked_request(step_report.pending_joybus_host_command_requests()[0])
                .pending_command()
                .command(),
            GbaGameBoyPlayerJoybusCommand::Transfer
        );
        assert_eq!(
            expect_game_boy_player_blocked_request(step_report.pending_joybus_host_command_requests()[0])
                .pending_command()
                .joybus_status(),
            expected_pending_status
        );
        assert_eq!(
            expect_game_boy_player_blocked_request(step_report.pending_joybus_host_command_requests()[0])
                .pending_command()
                .joybus_transmit_data(),
            0x1122_3344
        );
        assert_eq!(blocked_batch.pending_joybus_host_command_requests().len(), 1);
        assert_eq!(
            expect_game_boy_player_blocked_request(blocked_batch.pending_joybus_host_command_requests()[0])
                .pending_command()
                .joybus_status(),
            expected_pending_status
        );
        assert_eq!(blocked_batch.serviced_joybus_commands().len(), 1);
        assert_eq!(
            expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).response(),
            expected_serviced_response
        );
        assert!(!follow_up_step_report.blocked_on_joybus_host_work());
        assert_eq!(follow_up_step_report.machine_step_outcome_count(), 2);
    }
}

#[test]
fn service_pending_joybus_host_command_batch_executes_host_work_through_the_session() {
    let session_id = SessionId(83);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
        .unwrap();

    let serviced_commands = driver.service_pending_joybus_host_command_batch(1).unwrap();
    let follow_up_step_report = driver.step(0).unwrap();

    assert_eq!(serviced_commands.len(), 1);
    assert_eq!(
        expect_game_boy_player_serviced_command(serviced_commands[0])
            .request()
            .console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(serviced_commands[0])
            .request()
            .pending_command()
            .command(),
        emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(serviced_commands[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
    );
    assert!(!follow_up_step_report.blocked_on_joybus_host_work());
    assert_eq!(follow_up_step_report.machine_step_outcome_count(), 2);
    assert_eq!(
        driver
            .linked_session()
            .pending_joybus_host_command_requests()
            .unwrap(),
        Vec::new()
    );
}

#[test]
fn service_pending_joybus_host_command_batch_discards_stale_completed_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-service-pending-stale-frame-reset-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(137);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

            driver
                .step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT - 1)
                .unwrap();
            driver
                .load_machine_program(
                    1,
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&build_pending_joybus_host_transfer_multiboot_payload(0x1122_3344)),
                )
                .unwrap();

            let pending_requests = driver
                .wait_until_pending_joybus_host_command_requests()
                .unwrap();

            assert_eq!(pending_requests.pending_joybus_host_command_request_count(), 1);
            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            let serviced_commands = driver
                .service_pending_joybus_host_command_batch(pending_requests.pending_joybus_host_command_request_count())
                .unwrap();

            assert_eq!(serviced_commands.len(), 1);
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn service_pending_joybus_host_command_batch_refreshes_request_snapshots_after_a_blocked_step() {
    let session_id = SessionId(101);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0000, 0x1122_3344)
        .unwrap();

    let step_report = driver.step(0).unwrap();
    let stale_request = step_report.pending_joybus_host_command_requests()[0];

    driver
        .write_game_boy_player_joybus_status_for_test(0, 0x0030)
        .unwrap();
    let refreshed_request = driver
        .linked_session()
        .pending_joybus_host_command_requests()
        .unwrap()[0];

    let serviced_commands = driver
        .service_pending_joybus_host_command_batch(step_report.pending_joybus_host_command_request_count())
        .unwrap();
    let follow_up_step_report = driver.step(0).unwrap();

    assert!(step_report.blocked_on_joybus_host_work());
    assert_eq!(step_report.pending_joybus_host_command_request_count(), 1);
    assert_ne!(
        expect_game_boy_player_request(refreshed_request),
        expect_game_boy_player_blocked_request(stale_request)
    );
    assert_eq!(serviced_commands.len(), 1);
    assert_ne!(
        expect_game_boy_player_serviced_command(serviced_commands[0]).request(),
        expect_game_boy_player_blocked_request(stale_request)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(serviced_commands[0]).request(),
        expect_game_boy_player_request(refreshed_request)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(serviced_commands[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
    );
    assert!(!follow_up_step_report.blocked_on_joybus_host_work());
    assert_eq!(follow_up_step_report.machine_step_outcome_count(), 2);
    assert!(
        driver
            .linked_session()
            .pending_joybus_host_command_requests()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn service_blocked_joybus_host_work_preserves_the_blocked_step_snapshot_while_servicing_current_requests() {
    let session_id = SessionId(124);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0000, 0x1122_3344)
        .unwrap();

    let step_report = driver.step(0).unwrap();
    let stale_request = step_report.pending_joybus_host_command_requests()[0];

    driver
        .write_game_boy_player_joybus_status_for_test(0, 0x0030)
        .unwrap();

    let refreshed_request = driver
        .linked_session()
        .pending_joybus_host_command_requests()
        .unwrap()[0];
    let blocked_batch = driver.service_blocked_joybus_host_work(&step_report).unwrap();
    let follow_up_step_report = driver.step(0).unwrap();

    assert!(step_report.blocked_on_joybus_host_work());
    assert_eq!(blocked_batch.pending_joybus_host_command_requests().len(), 1);
    assert_eq!(blocked_batch.pending_joybus_host_command_requests()[0], stale_request);
    assert_eq!(blocked_batch.serviced_joybus_commands().len(), 1);
    assert_ne!(
        expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).request(),
        expect_game_boy_player_blocked_request(stale_request)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).request(),
        expect_game_boy_player_request(refreshed_request)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
    );
    assert!(!follow_up_step_report.blocked_on_joybus_host_work());
    assert_eq!(follow_up_step_report.machine_step_outcome_count(), 2);
}

#[test]
fn service_blocked_joybus_host_work_discards_stale_completed_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-service-blocked-stale-frame-reset-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(138);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

            driver
                .step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT - 1)
                .unwrap();
            driver
                .load_machine_program(
                    1,
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&build_pending_joybus_host_transfer_multiboot_payload(0x1122_3344)),
                )
                .unwrap();

            let pending_requests = driver
                .wait_until_pending_joybus_host_command_requests()
                .unwrap();

            assert_eq!(pending_requests.pending_joybus_host_command_request_count(), 1);
            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            let step_report = driver.step(0).unwrap();
            let blocked_batch = driver.service_blocked_joybus_host_work(&step_report).unwrap();

            assert_eq!(blocked_batch.pending_joybus_host_command_requests().len(), 1);
            assert_eq!(blocked_batch.serviced_joybus_commands().len(), 1);
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn service_blocked_joybus_host_work_rejects_additional_pending_requests_inserted_after_the_blocked_step() {
    let session_id = SessionId(126);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 3).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0000, 0x1122_3344)
        .unwrap();
    driver
        .prime_game_boy_player_joybus_host_transfer_request(2, 0x0040, 0x0030, 0x5566_7788)
        .unwrap();

    let step_report = driver.step(0).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(1, 0x0040, 0x0030, 0x99AA_BBCC)
        .unwrap();

    let batch_error = driver
        .service_blocked_joybus_host_work(&step_report)
        .unwrap_err();
    let pending_requests = driver
        .linked_session()
        .pending_joybus_host_command_requests()
        .unwrap();

    assert_eq!(
        batch_error.message(),
        "gba linked session expected blocked JoyBus host command batch to contain 3 pending request(s), but the blocked snapshot contained 2"
    );
    assert_eq!(pending_requests.len(), 3);
    assert_eq!(
        pending_requests
            .iter()
            .map(|request| expect_game_boy_player_request(*request).console_handle())
            .collect::<Vec<_>>(),
        vec![
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance),
            ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance),
            ConsoleHandle::new(session_id, 2, ConsoleKind::GameBoyAdvance),
        ]
    );
}

#[test]
fn service_blocked_joybus_host_work_rejects_console_order_drift_after_earlier_work_is_serviced() {
    let session_id = SessionId(127);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 3).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0000, 0x1122_3344)
        .unwrap();
    driver
        .prime_game_boy_player_joybus_host_transfer_request(2, 0x0040, 0x0030, 0x5566_7788)
        .unwrap();

    let step_report = driver.step(0).unwrap();

    driver.service_pending_joybus_host_command_batch(1).unwrap();
    driver
        .prime_game_boy_player_joybus_host_transfer_request(1, 0x0040, 0x0030, 0x99AA_BBCC)
        .unwrap();

    let batch_error = driver
        .service_blocked_joybus_host_work(&step_report)
        .unwrap_err();
    let pending_requests = driver
        .linked_session()
        .pending_joybus_host_command_requests()
        .unwrap();

    assert_eq!(
        batch_error.message(),
        "gba linked session expected blocked JoyBus host command batch entry 0 for session 127 GameBoyAdvance console 0, but the next pending request is session 127 GameBoyAdvance console 1"
    );
    assert_eq!(pending_requests.len(), 2);
    assert_eq!(
        pending_requests
            .iter()
            .map(|request| expect_game_boy_player_request(*request).console_handle())
            .collect::<Vec<_>>(),
        vec![
            ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance),
            ConsoleHandle::new(session_id, 2, ConsoleKind::GameBoyAdvance),
        ]
    );
}

#[test]
fn step_and_service_blocked_joybus_host_work_routes_blocked_step_coordination_through_the_driver() {
    let session_id = SessionId(125);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0000, 0x1122_3344)
        .unwrap();

    let (step_report, blocked_batch) = driver.step_and_service_blocked_joybus_host_work(0).unwrap();
    let follow_up_step_report = driver.step(0).unwrap();

    assert!(step_report.blocked_on_joybus_host_work());
    assert_eq!(step_report.pending_joybus_host_command_request_count(), 1);

    let blocked_batch = blocked_batch.expect("expected blocked JoyBus host-work batch");
    assert_eq!(
        blocked_batch.pending_joybus_host_command_requests(),
        step_report.pending_joybus_host_command_requests()
    );
    assert_eq!(blocked_batch.serviced_joybus_commands().len(), 1);
    assert_eq!(
        expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x08,
        }
    );
    assert!(!follow_up_step_report.blocked_on_joybus_host_work());
    assert_eq!(follow_up_step_report.machine_step_outcome_count(), 2);
}

#[test]
fn step_and_service_blocked_joybus_host_work_discards_stale_completed_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-driver-step-and-service-stale-frame-reset-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(139);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

            driver
                .step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT - 1)
                .unwrap();
            driver
                .load_machine_program(
                    1,
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&build_pending_joybus_host_transfer_multiboot_payload(0x1122_3344)),
                )
                .unwrap();

            let pending_requests = driver
                .wait_until_pending_joybus_host_command_requests()
                .unwrap();

            assert_eq!(pending_requests.pending_joybus_host_command_request_count(), 1);
            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            let (step_report, blocked_batch) = driver.step_and_service_blocked_joybus_host_work(0).unwrap();

            assert!(step_report.blocked_on_joybus_host_work());
            assert_eq!(step_report.pending_joybus_host_command_request_count(), 1);

            let blocked_batch = blocked_batch.expect("expected blocked JoyBus host-work batch");
            assert_eq!(blocked_batch.pending_joybus_host_command_requests().len(), 1);
            assert_eq!(blocked_batch.serviced_joybus_commands().len(), 1);
            assert_eq!(driver.queued_completed_frame_publication_count(), 0);
            assert!(driver.drain_completed_frame_publications().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn service_pending_joybus_host_command_batch_executes_multiple_pending_host_commands_in_console_order() {
    let session_id = SessionId(102);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0000, 0x1122_3344)
        .unwrap();
    driver
        .prime_game_boy_player_joybus_host_transfer_request(1, 0x0040, 0x0030, 0x5566_7788)
        .unwrap();

    let step_report = driver.step(0).unwrap();
    let serviced_commands = driver
        .service_pending_joybus_host_command_batch(step_report.pending_joybus_host_command_request_count())
        .unwrap();
    let follow_up_step_report = driver.step(0).unwrap();

    assert!(step_report.blocked_on_joybus_host_work());
    assert_eq!(step_report.pending_joybus_host_command_request_count(), 2);
    assert_eq!(
        step_report
            .pending_joybus_host_command_requests()
            .iter()
            .map(|request| expect_game_boy_player_blocked_request(*request).console_handle())
            .collect::<Vec<_>>(),
        vec![
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance),
            ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance),
        ]
    );
    assert_eq!(serviced_commands.len(), 2);
    assert_eq!(
        expect_game_boy_player_serviced_command(serviced_commands[0])
            .request()
            .console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(serviced_commands[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x08,
        }
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(serviced_commands[1])
            .request()
            .console_handle(),
        ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(serviced_commands[1]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x5566_7788,
            status: 0x38,
        }
    );
    assert!(!follow_up_step_report.blocked_on_joybus_host_work());
    assert_eq!(follow_up_step_report.machine_step_outcome_count(), 2);
    assert!(
        driver
            .linked_session()
            .pending_joybus_host_command_requests()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn service_pending_joybus_host_command_batch_limits_work_to_the_requested_pending_batch() {
    let session_id = SessionId(107);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0000, 0x1122_3344)
        .unwrap();
    driver
        .prime_game_boy_player_joybus_host_transfer_request(1, 0x0040, 0x0030, 0x5566_7788)
        .unwrap();

    let blocked_step_report = driver.step(0).unwrap();
    let first_service_batch = driver.service_pending_joybus_host_command_batch(1).unwrap();
    let partially_serviced_step_report = driver.step(0).unwrap();
    let second_service_batch = driver.service_pending_joybus_host_command_batch(1).unwrap();
    let fully_serviced_step_report = driver.step(0).unwrap();

    assert!(blocked_step_report.blocked_on_joybus_host_work());
    assert_eq!(blocked_step_report.pending_joybus_host_command_request_count(), 2);
    assert_eq!(first_service_batch.len(), 1);
    assert_eq!(
        expect_game_boy_player_serviced_command(first_service_batch[0])
            .request()
            .console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(first_service_batch[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x08,
        }
    );
    assert!(partially_serviced_step_report.blocked_on_joybus_host_work());
    assert_eq!(partially_serviced_step_report.pending_joybus_host_command_request_count(), 1);
    assert_eq!(
        expect_game_boy_player_blocked_request(partially_serviced_step_report.pending_joybus_host_command_requests()[0]).console_handle(),
        ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(second_service_batch.len(), 1);
    assert_eq!(
        expect_game_boy_player_serviced_command(second_service_batch[0])
            .request()
            .console_handle(),
        ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(second_service_batch[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x5566_7788,
            status: 0x38,
        }
    );
    assert!(!fully_serviced_step_report.blocked_on_joybus_host_work());
    assert!(
        driver
            .linked_session()
            .pending_joybus_host_command_requests()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn service_pending_joybus_host_command_batch_refreshes_remaining_requests_after_partial_service() {
    let session_id = SessionId(103);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0000, 0x1122_3344)
        .unwrap();
    driver
        .prime_game_boy_player_joybus_host_transfer_request(1, 0x0040, 0x0000, 0x5566_7788)
        .unwrap();

    let step_report = driver.step(0).unwrap();
    let stale_remaining_request = step_report.pending_joybus_host_command_requests()[1];

    let first_serviced_command = driver
        .service_next_pending_joybus_host_command()
        .unwrap()
        .unwrap();

    driver
        .write_game_boy_player_joybus_status_for_test(1, 0x0030)
        .unwrap();

    let remaining_serviced_commands = driver.service_pending_joybus_host_command_batch(1).unwrap();
    let follow_up_step_report = driver.step(0).unwrap();

    assert!(step_report.blocked_on_joybus_host_work());
    assert_eq!(step_report.pending_joybus_host_command_request_count(), 2);
    assert_eq!(
        step_report
            .pending_joybus_host_command_requests()
            .iter()
            .map(|request| expect_game_boy_player_blocked_request(*request).console_handle())
            .collect::<Vec<_>>(),
        vec![
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance),
            ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance),
        ]
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(first_serviced_command)
            .request()
            .console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(first_serviced_command).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x08,
        }
    );
    assert_eq!(remaining_serviced_commands.len(), 1);
    assert_ne!(
        expect_game_boy_player_serviced_command(remaining_serviced_commands[0]).request(),
        expect_game_boy_player_blocked_request(stale_remaining_request)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(remaining_serviced_commands[0])
            .request()
            .console_handle(),
        ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(remaining_serviced_commands[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x5566_7788,
            status: 0x38,
        }
    );
    assert!(!follow_up_step_report.blocked_on_joybus_host_work());
    assert_eq!(follow_up_step_report.machine_step_outcome_count(), 2);
    assert!(
        driver
            .linked_session()
            .pending_joybus_host_command_requests()
            .unwrap()
            .is_empty()
    );
}

fn expect_game_boy_player_request(request: GbaLinkedSessionJoybusHostCommandRequest) -> GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest {
    match request {
        GbaLinkedSessionJoybusHostCommandRequest::GameBoyPlayer(request) => request,
    }
}

fn expect_game_boy_player_blocked_request(
    blocked_request: HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest
) -> HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest {
    match blocked_request {
        GbaLinkedSessionJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => blocked_request,
    }
}

fn expect_game_boy_player_serviced_command(
    serviced_command: HeadlessGbaLinkedSessionServicedJoybusCommand
) -> HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand {
    match serviced_command {
        HeadlessGbaLinkedSessionServicedJoybusCommand::GameBoyPlayer(serviced_command) => serviced_command,
    }
}

fn create_temporary_media_directory(test_name: &str) -> PathBuf {
    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temporary_directory = std::env::temp_dir().join(format!("dolrus-{test_name}-{unique_suffix}"));
    fs::create_dir_all(&temporary_directory).unwrap();
    temporary_directory
}
