use super::super::gba_linked_session_test_support::*;

#[test]
fn load_machine_program_rejects_replacement_while_a_linked_serial_transfer_is_active() {
    std::thread::Builder::new()
        .name("emulation-session-program-load-busy-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut session = GbaLinkedSession::new(SessionId(103), 2).unwrap();
            let replacement_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"BUSY SLOT\0\0\0", b"BSY1", Some((0x0100, b"FLASH1M_V")));

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);

            let load_error = session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&replacement_cartridge_rom_bytes))
                .unwrap_err();

            assert_eq!(
                load_error.message(),
                "gba linked session cannot replace machine 1 while 1 attached console remain in an active linked serial transfer"
            );
            assert!(session.machine_load_report(1).unwrap().is_none());
            assert!(
                session
                    .machine(0)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap()
                    .is_some()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn load_machine_program_rejects_replacement_while_pending_joybus_host_work_exists() {
    std::thread::Builder::new()
        .name("emulation-session-program-load-pending-joybus-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(107);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let replacement_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"JOYBUS LOAD\0", b"JLD1", Some((0x0100, b"FLASH1M_V")));

            configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

            let load_error = session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&replacement_cartridge_rom_bytes))
                .unwrap_err();

            assert_eq!(
                load_error.message(),
                "gba linked session cannot replace machine 1 while 1 attached console remain blocked on pending JoyBus host work"
            );
            assert!(session.machine_load_report(1).unwrap().is_none());
            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .pending_serial_joybus_host_command()
                    .unwrap(),
                Some(GbaSerialJoybusCommand::Transfer)
            );
            assert_eq!(session.pending_joybus_host_command_requests().unwrap().len(), 1);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn update_machine_cartridge_state_rejects_scan_card_updates_while_a_linked_serial_transfer_is_active() {
    std::thread::Builder::new()
        .name("emulation-session-program-scan-card-busy-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut session = GbaLinkedSession::new(SessionId(111), 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"E-READER\0\0\0\0", b"PSAE", Some((0x0100, b"FLASH1M_V")));

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();
            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);

            let queue_error = session
                .update_machine_cartridge_state(1, None, &[&[0x12, 0x34, 0x56]])
                .unwrap_err();

            assert_eq!(
                queue_error.message(),
                "gba linked session cannot replace machine 1 while 1 attached console remain in an active linked serial transfer"
            );
            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn update_machine_cartridge_state_rejects_scan_card_updates_while_pending_joybus_host_work_exists() {
    std::thread::Builder::new()
        .name("emulation-session-program-scan-card-pending-joybus-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(112);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"E-READER\0\0\0\0", b"PSAE", Some((0x0100, b"FLASH1M_V")));

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();
            configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

            let queue_error = session
                .update_machine_cartridge_state(1, None, &[&[0x12, 0x34, 0x56]])
                .unwrap_err();

            assert_eq!(
                queue_error.message(),
                "gba linked session cannot replace machine 1 while 1 attached console remain blocked on pending JoyBus host work"
            );
            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn update_machine_cartridge_state_rejects_save_updates_while_a_linked_serial_transfer_is_active() {
    std::thread::Builder::new()
        .name("emulation-session-program-save-busy-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut session = GbaLinkedSession::new(SessionId(113), 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"SAVE SLOT\0\0\0", b"SAV1", Some((0x0120, b"SRAM_V")));
            let replacement_cartridge_save_bytes = vec![0xA5; 0x0000_8000];

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();
            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);

            let save_error = session
                .update_machine_cartridge_state(1, Some(&replacement_cartridge_save_bytes), &[])
                .unwrap_err();

            assert_eq!(
                save_error.message(),
                "gba linked session cannot replace machine 1 while 1 attached console remain in an active linked serial transfer"
            );
            assert_eq!(session.machine(1).unwrap().cartridge_save_bytes().unwrap(), Some(vec![0xFF; 0x8000]));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn update_machine_cartridge_state_rejects_save_updates_while_pending_joybus_host_work_exists() {
    std::thread::Builder::new()
        .name("emulation-session-program-save-pending-joybus-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(114);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"SAVE SLOT\0\0\0", b"SAV1", Some((0x0120, b"SRAM_V")));
            let replacement_cartridge_save_bytes = vec![0xA5; 0x0000_8000];

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();
            configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x5566_7788);

            let save_error = session
                .update_machine_cartridge_state(1, Some(&replacement_cartridge_save_bytes), &[])
                .unwrap_err();

            assert_eq!(
                save_error.message(),
                "gba linked session cannot replace machine 1 while 1 attached console remain blocked on pending JoyBus host work"
            );
            assert_eq!(session.machine(1).unwrap().cartridge_save_bytes().unwrap(), Some(vec![0xFF; 0x8000]));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn clear_machine_program_rejects_replacement_while_pending_joybus_host_work_exists() {
    std::thread::Builder::new()
        .name("emulation-session-program-clear-pending-joybus-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(108);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"JOYBUS CLR\0\0", b"JCL1", Some((0x0120, b"SRAM_V")));

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();
            configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x5566_7788);

            let clear_error = session.clear_machine_program(1).unwrap_err();

            assert_eq!(
                clear_error.message(),
                "gba linked session cannot replace machine 1 while 1 attached console remain blocked on pending JoyBus host work"
            );
            assert_eq!(session.machine_load_report(1).unwrap().unwrap().boot_path(), GbaMachineBootPath::SkipBios);
            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .pending_serial_joybus_host_command()
                    .unwrap(),
                Some(GbaSerialJoybusCommand::Transfer)
            );
            assert_eq!(session.pending_joybus_host_command_requests().unwrap().len(), 1);
        })
        .unwrap()
        .join()
        .unwrap();
}
