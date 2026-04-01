use super::gba_linked_session_test_support::*;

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
fn from_machines_builds_load_reports_for_preloaded_media() {
    std::thread::Builder::new()
        .name("emulation-session-from-machines-load-report-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(122);
            let bios_bytes = build_test_bios_with_official_checksum();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"E-READER\0\0\0\0", b"PSAE", Some((0x0100, b"FLASH1M_V")));
            let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();

            let mut bios_machine = GbaMachine::new().unwrap();
            bios_machine.load_bios_bytes(&bios_bytes).unwrap();

            let mut cartridge_machine = GbaMachine::new().unwrap();
            cartridge_machine
                .load_cartridge_rom_bytes(&cartridge_rom_bytes)
                .unwrap();
            cartridge_machine.provision_cartridge_e_reader(true).unwrap();
            cartridge_machine
                .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
                .unwrap();

            let mut multiboot_machine = GbaMachine::new().unwrap();
            multiboot_machine
                .load_multiboot_payload_bytes(&multiboot_payload_bytes)
                .unwrap();

            let session = GbaLinkedSession::from_machines(session_id, vec![bios_machine, cartridge_machine, multiboot_machine]).unwrap();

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

            assert_eq!(session.machine_load_report(1).unwrap().unwrap().boot_path(), GbaMachineBootPath::SkipBios);
            assert_eq!(
                session
                    .machine_load_report(1)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .header()
                    .game_code_text(),
                "PSAE"
            );
            assert!(
                session
                    .machine_load_report(1)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .provisioned_e_reader()
            );
            assert_eq!(
                session
                    .machine_load_report(1)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                1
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
fn set_pressed_keys_routes_to_the_requested_console_only() {
    let session_id = SessionId(96);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session.write_key_control(1, 0x4000 | 0x0001).unwrap();

    assert!(!session.set_pressed_keys(0, 0x0001).unwrap());
    assert!(session.set_pressed_keys(1, 0x0001).unwrap());
}
