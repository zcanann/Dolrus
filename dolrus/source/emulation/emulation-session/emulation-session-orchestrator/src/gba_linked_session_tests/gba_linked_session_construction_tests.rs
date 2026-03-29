use super::gba_linked_session_test_support::*;

const TEST_OFFICIAL_GBA_BIOS_CHECKSUM: u32 = 0xBAAE_187F;
const TEST_GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;

#[test]
fn new_session_tracks_gba_handles_and_synchronizes_multiplayer_topology() {
    let session_id = SessionId(23);
    let session = GbaLinkedSession::new(session_id, 3).unwrap();
    let topology_summary = session.topology_summary();

    assert_eq!(topology_summary.session_id(), session_id);
    assert_eq!(topology_summary.console_handles().len(), 3);
    assert_eq!(
        topology_summary.console_handles()[0],
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        topology_summary.console_handles()[1],
        ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(topology_summary.console_count_by_kind(ConsoleKind::GameBoyAdvance), 3);

    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

    assert_eq!(machine_0_state.mode(), GbaSerialMode::Gpio);
    assert_eq!(machine_0_state.multiplayer_device_id(), 0);
    assert_eq!(machine_0_state.connected_device_count(), 2);
    assert_eq!(machine_1_state.multiplayer_device_id(), 1);
    assert_eq!(machine_1_state.connected_device_count(), 2);
    assert_eq!(machine_2_state.multiplayer_device_id(), 2);
    assert_eq!(machine_2_state.connected_device_count(), 2);
    assert!(session.machine_load_report(0).unwrap().is_none());
    assert!(session.machine_load_report(1).unwrap().is_none());
    assert!(session.machine_load_report(2).unwrap().is_none());
}

#[test]
fn from_machines_tracks_gba_handles_and_synchronizes_multiplayer_topology() {
    let session_id = SessionId(89);
    let session = GbaLinkedSession::from_machines(session_id, vec![GbaMachine::new().unwrap(), GbaMachine::new().unwrap()]).unwrap();
    let topology_summary = session.topology_summary();

    assert_eq!(topology_summary.session_id(), session_id);
    assert_eq!(topology_summary.console_handles().len(), 2);
    assert_eq!(
        topology_summary.console_handles()[0],
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        topology_summary.console_handles()[1],
        ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(topology_summary.console_count_by_kind(ConsoleKind::GameBoyAdvance), 2);

    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();

    assert_eq!(machine_0_state.mode(), GbaSerialMode::Gpio);
    assert_eq!(machine_0_state.multiplayer_device_id(), 0);
    assert_eq!(machine_0_state.connected_device_count(), 1);
    assert_eq!(machine_1_state.multiplayer_device_id(), 1);
    assert_eq!(machine_1_state.connected_device_count(), 1);
    assert!(session.machine_load_report(0).unwrap().is_none());
    assert!(session.machine_load_report(1).unwrap().is_none());
}

#[test]
fn from_loaded_machines_preserves_per_console_load_reports_and_synchronizes_multiplayer_topology() {
    std::thread::Builder::new()
        .name("emulation-session-loaded-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(90);
            let bios_bytes = vec![0u8; 0x0000_4000];
            let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
            let session = GbaLinkedSession::from_loaded_machines(
                session_id,
                vec![
                    GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes)).unwrap(),
                    GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)).unwrap(),
                ],
            )
            .unwrap();

            let topology_summary = session.topology_summary();
            let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
            let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
            let machine_0_load_report = session.machine_load_report(0).unwrap().unwrap();
            let machine_1_load_report = session.machine_load_report(1).unwrap().unwrap();

            assert_eq!(topology_summary.session_id(), session_id);
            assert_eq!(topology_summary.console_handles().len(), 2);
            assert_eq!(
                topology_summary.console_handles()[0],
                ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
            );
            assert_eq!(
                topology_summary.console_handles()[1],
                ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
            );
            assert_eq!(machine_0_state.multiplayer_device_id(), 0);
            assert_eq!(machine_0_state.connected_device_count(), 1);
            assert_eq!(machine_1_state.multiplayer_device_id(), 1);
            assert_eq!(machine_1_state.connected_device_count(), 1);
            assert_eq!(machine_0_load_report.boot_path(), GbaMachineBootPath::Bios);
            assert!(machine_0_load_report.firmware_metadata().is_some());
            assert!(machine_0_load_report.cartridge_metadata().is_none());
            assert_eq!(machine_1_load_report.boot_path(), GbaMachineBootPath::Multiboot);
            assert!(machine_1_load_report.firmware_metadata().is_none());
            assert!(machine_1_load_report.cartridge_metadata().is_none());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn from_loaded_machines_preserves_mixed_media_boot_precedence_per_console() {
    std::thread::Builder::new()
        .name("emulation-session-mixed-media-loaded-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(91);
            let bios_bytes = build_test_bios_with_official_checksum();
            let bios_preferred_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"BIOS FIRST\0\0", b"BIO1", Some((0x0100, b"FLASH1M_V")));
            let skip_bios_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"SKIP BIOS\0\0\0", b"SKP1", Some((0x0120, b"SRAM_V")));
            let bios_multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
            let skip_bios_multiboot_payload_bytes = 0xE3A0_0002u32.to_le_bytes();
            let multiboot_only_payload_bytes = 0xE3A0_0003u32.to_le_bytes();
            let session = GbaLinkedSession::from_loaded_machines(
                session_id,
                vec![
                    GbaProgramLoader::load_machine(
                        GbaProgramLoadRequest::new()
                            .with_bios_bytes(&bios_bytes)
                            .with_cartridge_rom_bytes(&bios_preferred_cartridge_rom_bytes)
                            .with_multiboot_ewram_payload_bytes(&bios_multiboot_payload_bytes),
                    )
                    .unwrap(),
                    GbaProgramLoader::load_machine(
                        GbaProgramLoadRequest::new()
                            .with_cartridge_rom_bytes(&skip_bios_cartridge_rom_bytes)
                            .with_multiboot_ewram_payload_bytes(&skip_bios_multiboot_payload_bytes),
                    )
                    .unwrap(),
                    GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_only_payload_bytes)).unwrap(),
                ],
            )
            .unwrap();

            let machine_0_load_report = session.machine_load_report(0).unwrap().unwrap();
            let machine_1_load_report = session.machine_load_report(1).unwrap().unwrap();
            let machine_2_load_report = session.machine_load_report(2).unwrap().unwrap();

            assert_eq!(machine_0_load_report.boot_path(), GbaMachineBootPath::Bios);
            assert_eq!(
                machine_0_load_report
                    .firmware_metadata()
                    .unwrap()
                    .bios_checksum(),
                TEST_OFFICIAL_GBA_BIOS_CHECKSUM
            );
            assert!(
                machine_0_load_report
                    .cartridge_metadata()
                    .unwrap()
                    .detected_save_type()
                    .is_some()
            );
            assert_eq!(
                machine_0_load_report
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_title_text(),
                "BIOS FIRST"
            );
            assert_eq!(
                machine_0_load_report
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_code_text(),
                "BIO1"
            );

            assert_eq!(machine_1_load_report.boot_path(), GbaMachineBootPath::SkipBios);
            assert!(machine_1_load_report.firmware_metadata().is_none());
            assert!(
                machine_1_load_report
                    .cartridge_metadata()
                    .unwrap()
                    .detected_save_type()
                    .is_some()
            );
            assert_eq!(
                machine_1_load_report
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_title_text(),
                "SKIP BIOS"
            );
            assert_eq!(
                machine_1_load_report
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_code_text(),
                "SKP1"
            );

            assert_eq!(machine_2_load_report.boot_path(), GbaMachineBootPath::Multiboot);
            assert!(machine_2_load_report.firmware_metadata().is_none());
            assert!(machine_2_load_report.cartridge_metadata().is_none());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn from_program_load_requests_preserves_mixed_media_boot_precedence_per_console() {
    std::thread::Builder::new()
        .name("emulation-session-mixed-media-program-load-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(92);
            let bios_bytes = build_test_bios_with_official_checksum();
            let bios_preferred_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"BIOS FIRST\0\0", b"BIO1", Some((0x0100, b"FLASH1M_V")));
            let skip_bios_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"SKIP BIOS\0\0\0", b"SKP1", Some((0x0120, b"SRAM_V")));
            let bios_multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
            let skip_bios_multiboot_payload_bytes = 0xE3A0_0002u32.to_le_bytes();
            let multiboot_only_payload_bytes = 0xE3A0_0003u32.to_le_bytes();
            let session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new()
                        .with_bios_bytes(&bios_bytes)
                        .with_cartridge_rom_bytes(&bios_preferred_cartridge_rom_bytes)
                        .with_multiboot_ewram_payload_bytes(&bios_multiboot_payload_bytes),
                    GbaProgramLoadRequest::new()
                        .with_cartridge_rom_bytes(&skip_bios_cartridge_rom_bytes)
                        .with_multiboot_ewram_payload_bytes(&skip_bios_multiboot_payload_bytes),
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_only_payload_bytes),
                ],
            )
            .unwrap();

            assert_eq!(session.machine_load_report(0).unwrap().unwrap().boot_path(), GbaMachineBootPath::Bios);
            assert_eq!(
                session
                    .machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .firmware_metadata()
                    .unwrap()
                    .bios_checksum(),
                TEST_OFFICIAL_GBA_BIOS_CHECKSUM
            );
            assert_eq!(
                session
                    .machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_code_text(),
                "BIO1"
            );

            assert_eq!(session.machine_load_report(1).unwrap().unwrap().boot_path(), GbaMachineBootPath::SkipBios);
            assert!(
                session
                    .machine_load_report(1)
                    .unwrap()
                    .unwrap()
                    .firmware_metadata()
                    .is_none()
            );
            assert_eq!(
                session
                    .machine_load_report(1)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_code_text(),
                "SKP1"
            );

            assert_eq!(session.machine_load_report(2).unwrap().unwrap().boot_path(), GbaMachineBootPath::Multiboot);
            assert!(
                session
                    .machine_load_report(2)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .is_none()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn from_optional_loaded_machines_preserves_sparse_load_reports_and_builds_blank_consoles() {
    std::thread::Builder::new()
        .name("emulation-session-mixed-loaded-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(94);
            let bios_bytes = vec![0u8; 0x0000_4000];
            let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
            let session = GbaLinkedSession::from_optional_loaded_machines(
                session_id,
                vec![
                    Some(GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes)).unwrap()),
                    None,
                    Some(GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)).unwrap()),
                ],
            )
            .unwrap();

            let topology_summary = session.topology_summary();
            let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
            let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
            let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

            assert_eq!(topology_summary.session_id(), session_id);
            assert_eq!(topology_summary.console_handles().len(), 3);
            assert_eq!(machine_0_state.multiplayer_device_id(), 0);
            assert_eq!(machine_0_state.connected_device_count(), 2);
            assert_eq!(machine_1_state.multiplayer_device_id(), 1);
            assert_eq!(machine_1_state.connected_device_count(), 2);
            assert_eq!(machine_2_state.multiplayer_device_id(), 2);
            assert_eq!(machine_2_state.connected_device_count(), 2);
            assert_eq!(session.machine_load_report(0).unwrap().unwrap().boot_path(), GbaMachineBootPath::Bios);
            assert!(
                session
                    .machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .firmware_metadata()
                    .is_some()
            );
            assert!(session.machine_load_report(1).unwrap().is_none());
            assert_eq!(session.machine_load_report(2).unwrap().unwrap().boot_path(), GbaMachineBootPath::Multiboot);
            assert!(
                session
                    .machine_load_report(2)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .is_none()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn from_optional_program_load_requests_preserves_sparse_mixed_media_reports() {
    std::thread::Builder::new()
        .name("emulation-session-sparse-mixed-media-program-load-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(93);
            let bios_bytes = build_test_bios_with_official_checksum();
            let bios_preferred_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"BIOS MIXED\0\0", b"BMX1", Some((0x0100, b"FLASH1M_V")));
            let skip_bios_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"SPARSE SKIP\0", b"SPS1", Some((0x0140, b"SRAM_V")));
            let bios_multiboot_payload_bytes = 0xE3A0_0011u32.to_le_bytes();
            let skip_bios_multiboot_payload_bytes = 0xE3A0_0012u32.to_le_bytes();
            let session = GbaLinkedSession::from_optional_program_load_requests(
                session_id,
                &[
                    Some(
                        GbaProgramLoadRequest::new()
                            .with_bios_bytes(&bios_bytes)
                            .with_cartridge_rom_bytes(&bios_preferred_cartridge_rom_bytes)
                            .with_multiboot_ewram_payload_bytes(&bios_multiboot_payload_bytes),
                    ),
                    None,
                    Some(
                        GbaProgramLoadRequest::new()
                            .with_cartridge_rom_bytes(&skip_bios_cartridge_rom_bytes)
                            .with_multiboot_ewram_payload_bytes(&skip_bios_multiboot_payload_bytes),
                    ),
                ],
            )
            .unwrap();

            assert_eq!(session.machine_load_report(0).unwrap().unwrap().boot_path(), GbaMachineBootPath::Bios);
            assert_eq!(
                session
                    .machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .firmware_metadata()
                    .unwrap()
                    .bios_checksum(),
                TEST_OFFICIAL_GBA_BIOS_CHECKSUM
            );
            assert_eq!(
                session
                    .machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_code_text(),
                "BMX1"
            );

            assert!(session.machine_load_report(1).unwrap().is_none());

            assert_eq!(session.machine_load_report(2).unwrap().unwrap().boot_path(), GbaMachineBootPath::SkipBios);
            assert!(
                session
                    .machine_load_report(2)
                    .unwrap()
                    .unwrap()
                    .firmware_metadata()
                    .is_none()
            );
            assert_eq!(
                session
                    .machine_load_report(2)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_title_text(),
                "SPARSE SKIP"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn from_machine_count_and_optional_program_load_requests_preserves_sparse_reports_and_builds_trailing_blank_consoles() {
    std::thread::Builder::new()
        .name("emulation-session-padded-sparse-program-load-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(97);
            let bios_bytes = build_test_bios_with_official_checksum();
            let skip_bios_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"PADDED SKIP\0", b"PAD1", Some((0x0140, b"SRAM_V")));
            let skip_bios_multiboot_payload_bytes = 0xE3A0_0031u32.to_le_bytes();
            let session = GbaLinkedSession::from_machine_count_and_optional_program_load_requests(
                session_id,
                4,
                &[
                    Some(GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes)),
                    None,
                    Some(
                        GbaProgramLoadRequest::new()
                            .with_cartridge_rom_bytes(&skip_bios_cartridge_rom_bytes)
                            .with_multiboot_ewram_payload_bytes(&skip_bios_multiboot_payload_bytes),
                    ),
                ],
            )
            .unwrap();

            let topology_summary = session.topology_summary();

            assert_eq!(topology_summary.session_id(), session_id);
            assert_eq!(topology_summary.console_handles().len(), 4);
            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .connected_device_count(),
                3
            );
            assert_eq!(
                session
                    .machine(3)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .connected_device_count(),
                3
            );
            assert_eq!(session.machine_load_report(0).unwrap().unwrap().boot_path(), GbaMachineBootPath::Bios);
            assert!(session.machine_load_report(1).unwrap().is_none());
            assert_eq!(session.machine_load_report(2).unwrap().unwrap().boot_path(), GbaMachineBootPath::SkipBios);
            assert_eq!(
                session
                    .machine_load_report(2)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_code_text(),
                "PAD1"
            );
            assert!(session.machine_load_report(3).unwrap().is_none());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn from_machine_count_and_optional_program_load_requests_rejects_more_slots_than_requested_machines() {
    let session_error = GbaLinkedSession::from_machine_count_and_optional_program_load_requests(SessionId(98), 1, &[None, None]).unwrap_err();

    assert_eq!(
        session_error.message(),
        "gba linked session expected at most 1 optional program load request slots, but received 2"
    );
}

#[test]
fn from_optional_loaded_machines_preserves_sparse_mixed_media_reports() {
    std::thread::Builder::new()
        .name("emulation-session-sparse-mixed-media-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(95);
            let bios_bytes = build_test_bios_with_official_checksum();
            let bios_preferred_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"BIOS MIXED\0\0", b"BMX1", Some((0x0100, b"FLASH1M_V")));
            let skip_bios_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"SPARSE SKIP\0", b"SPS1", Some((0x0140, b"SRAM_V")));
            let bios_multiboot_payload_bytes = 0xE3A0_0011u32.to_le_bytes();
            let skip_bios_multiboot_payload_bytes = 0xE3A0_0012u32.to_le_bytes();
            let session = GbaLinkedSession::from_optional_loaded_machines(
                session_id,
                vec![
                    Some(
                        GbaProgramLoader::load_machine(
                            GbaProgramLoadRequest::new()
                                .with_bios_bytes(&bios_bytes)
                                .with_cartridge_rom_bytes(&bios_preferred_cartridge_rom_bytes)
                                .with_multiboot_ewram_payload_bytes(&bios_multiboot_payload_bytes),
                        )
                        .unwrap(),
                    ),
                    None,
                    Some(
                        GbaProgramLoader::load_machine(
                            GbaProgramLoadRequest::new()
                                .with_cartridge_rom_bytes(&skip_bios_cartridge_rom_bytes)
                                .with_multiboot_ewram_payload_bytes(&skip_bios_multiboot_payload_bytes),
                        )
                        .unwrap(),
                    ),
                ],
            )
            .unwrap();

            assert_eq!(session.machine_load_report(0).unwrap().unwrap().boot_path(), GbaMachineBootPath::Bios);
            assert_eq!(
                session
                    .machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .firmware_metadata()
                    .unwrap()
                    .bios_checksum(),
                TEST_OFFICIAL_GBA_BIOS_CHECKSUM
            );
            assert_eq!(
                session
                    .machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_code_text(),
                "BMX1"
            );

            assert!(session.machine_load_report(1).unwrap().is_none());

            assert_eq!(session.machine_load_report(2).unwrap().unwrap().boot_path(), GbaMachineBootPath::SkipBios);
            assert!(
                session
                    .machine_load_report(2)
                    .unwrap()
                    .unwrap()
                    .firmware_metadata()
                    .is_none()
            );
            assert!(
                session
                    .machine_load_report(2)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .detected_save_type()
                    .is_some()
            );
            assert_eq!(
                session
                    .machine_load_report(2)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_title_text(),
                "SPARSE SKIP"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_pressed_keys_routes_to_the_requested_console_only() {
    let session_id = SessionId(96);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(1)
        .unwrap()
        .write_key_control(0x4000 | 0x0001)
        .unwrap();

    assert!(!session.set_pressed_keys(0, 0x0001).unwrap());
    assert!(session.set_pressed_keys(1, 0x0001).unwrap());
}

fn build_test_bios_with_official_checksum() -> Vec<u8> {
    let mut bios_bytes = vec![0u8; TEST_GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&TEST_OFFICIAL_GBA_BIOS_CHECKSUM.to_le_bytes());
    bios_bytes
}

fn build_test_cartridge_rom(
    rom_byte_count: usize,
    game_title: &[u8; 12],
    game_code: &[u8; 4],
    save_signature: Option<(usize, &[u8])>,
) -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(game_title);
    rom_bytes[0x00AC..0x00B0].copy_from_slice(game_code);
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = compute_test_cartridge_header_checksum(&rom_bytes);
    if let Some((signature_offset, signature_bytes)) = save_signature {
        rom_bytes[signature_offset..signature_offset + signature_bytes.len()].copy_from_slice(signature_bytes);
    }

    rom_bytes
}

fn compute_test_cartridge_header_checksum(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}
