use super::super::gba_linked_session_test_support::*;

#[test]
fn load_machine_program_updates_only_the_requested_console_and_resynchronizes_topology() {
    std::thread::Builder::new()
        .name("emulation-session-program-load-replace-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(101);
            let mut session = GbaLinkedSession::new(session_id, 3).unwrap();
            let bios_bytes = build_test_bios_with_official_checksum();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"RELOAD SLOT\0", b"RLD1", Some((0x0100, b"FLASH1M_V")));

            let load_report = session
                .load_machine_program(
                    1,
                    GbaProgramLoadRequest::new()
                        .with_bios_bytes(&bios_bytes)
                        .with_cartridge_rom_bytes(&cartridge_rom_bytes),
                )
                .unwrap();

            assert_eq!(load_report.boot_path(), GbaMachineBootPath::Bios);
            assert!(session.machine_load_report(0).unwrap().is_none());
            assert_eq!(session.machine_load_report(1).unwrap().unwrap(), &load_report);
            assert!(session.machine_load_report(2).unwrap().is_none());

            let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
            let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
            let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

            assert_eq!(machine_0_state.multiplayer_device_id(), 0);
            assert_eq!(machine_0_state.connected_device_count(), 2);
            assert_eq!(machine_1_state.multiplayer_device_id(), 1);
            assert_eq!(machine_1_state.connected_device_count(), 2);
            assert_eq!(machine_2_state.multiplayer_device_id(), 2);
            assert_eq!(machine_2_state.connected_device_count(), 2);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn clear_machine_program_discards_the_existing_load_report_and_rebuilds_a_blank_console() {
    std::thread::Builder::new()
        .name("emulation-session-program-clear-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(102);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"CLEAR SLOT\0\0", b"CLR1", Some((0x0120, b"SRAM_V")));

            session
                .load_machine_program(0, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();

            assert_eq!(session.machine_load_report(0).unwrap().unwrap().boot_path(), GbaMachineBootPath::SkipBios);

            session.clear_machine_program(0).unwrap();

            assert!(session.machine_load_report(0).unwrap().is_none());
            assert!(session.machine_load_report(1).unwrap().is_none());

            let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
            let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();

            assert_eq!(machine_0_state.mode(), GbaSerialMode::Gpio);
            assert_eq!(machine_0_state.multiplayer_device_id(), 0);
            assert_eq!(machine_0_state.connected_device_count(), 1);
            assert_eq!(machine_1_state.multiplayer_device_id(), 1);
            assert_eq!(machine_1_state.connected_device_count(), 1);
        })
        .unwrap()
        .join()
        .unwrap();
}
