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
