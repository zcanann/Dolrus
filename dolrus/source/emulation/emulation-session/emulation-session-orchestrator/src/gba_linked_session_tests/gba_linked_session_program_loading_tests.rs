use super::gba_linked_session_test_support::*;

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

#[test]
fn update_machine_cartridge_state_refreshes_only_the_requested_console_load_report_for_scan_cards() {
    std::thread::Builder::new()
        .name("emulation-session-program-queue-e-reader-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(109);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"E-READER\0\0\0\0", b"PSAE", Some((0x0100, b"FLASH1M_V")));

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();

            let refreshed_load_report = session
                .update_machine_cartridge_state(1, None, &[&[0x12, 0x34, 0x56]])
                .unwrap();

            assert!(session.machine_load_report(0).unwrap().is_none());
            assert_eq!(
                refreshed_load_report
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                1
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
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .cartridge_queued_e_reader_scan_card_count()
                    .unwrap(),
                1
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn update_machine_cartridge_state_accumulates_queued_scan_cards_across_multiple_updates() {
    std::thread::Builder::new()
        .name("emulation-session-program-queue-e-reader-accumulate-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(115);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"E-READER\0\0\0\0", b"PSAE", Some((0x0100, b"FLASH1M_V")));

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();

            let first_refresh = session
                .update_machine_cartridge_state(1, None, &[&[0x12, 0x34]])
                .unwrap();
            let second_refresh = session
                .update_machine_cartridge_state(1, None, &[&[0x56, 0x78]])
                .unwrap();

            assert!(session.machine_load_report(0).unwrap().is_none());
            assert_eq!(
                first_refresh
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                1
            );
            assert_eq!(
                second_refresh
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                2
            );
            assert_eq!(
                session
                    .machine_load_report(1)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                2
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .cartridge_queued_e_reader_scan_card_count()
                    .unwrap(),
                2
            );

            let scan_status = session
                .machine(1)
                .unwrap()
                .cartridge_e_reader_scan_status()
                .unwrap()
                .unwrap();
            assert!(!scan_status.scan_enabled());
            assert_eq!(scan_status.scan_x(), 0);
            assert_eq!(scan_status.scan_y(), 0);
            assert_eq!(scan_status.queued_scan_card_count(), 2);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn update_machine_cartridge_state_preserves_reset_scan_progress_and_restart_consumes_a_newly_queued_card() {
    std::thread::Builder::new()
        .name("emulation-session-program-queue-e-reader-reset-restart-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(116);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"E-READER\0\0\0\0", b"PSAE", Some((0x0100, b"FLASH1M_V")));

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();
            session
                .update_machine_cartridge_state(1, None, &[&[0x12, 0x34]])
                .unwrap();
            session
                .set_machine_cartridge_e_reader_scan_height(1, 1)
                .unwrap();
            session
                .set_machine_cartridge_e_reader_scan_enabled(1, true)
                .unwrap();
            session.advance_machine_cartridge_e_reader_scanline(1).unwrap();
            session.reset_machine_cartridge_e_reader(1).unwrap();

            let scan_status_after_reset = session
                .machine(1)
                .unwrap()
                .cartridge_e_reader_scan_status()
                .unwrap()
                .unwrap();
            assert!(!scan_status_after_reset.scan_enabled());
            assert_eq!(scan_status_after_reset.scan_x(), 210);
            assert_eq!(scan_status_after_reset.scan_y(), 0);
            assert_eq!(scan_status_after_reset.activated_scan_card_count(), 1);
            assert_eq!(scan_status_after_reset.queued_scan_card_count(), 0);
            assert_eq!(scan_status_after_reset.active_scan_card_scanline_block_count(), 1);
            assert_eq!(scan_status_after_reset.remaining_scanline_block_count(), 0);

            let refreshed_load_report = session
                .update_machine_cartridge_state(1, None, &[&[0x56, 0x78]])
                .unwrap();

            assert_eq!(
                refreshed_load_report
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                1
            );

            let scan_status_after_queue_update = session
                .machine(1)
                .unwrap()
                .cartridge_e_reader_scan_status()
                .unwrap()
                .unwrap();
            assert!(!scan_status_after_queue_update.scan_enabled());
            assert_eq!(scan_status_after_queue_update.scan_x(), 210);
            assert_eq!(scan_status_after_queue_update.scan_y(), 0);
            assert_eq!(scan_status_after_queue_update.activated_scan_card_count(), 1);
            assert_eq!(scan_status_after_queue_update.queued_scan_card_count(), 1);
            assert_eq!(scan_status_after_queue_update.active_scan_card_scanline_block_count(), 1);
            assert_eq!(scan_status_after_queue_update.remaining_scanline_block_count(), 0);

            session
                .set_machine_cartridge_e_reader_scan_enabled(1, true)
                .unwrap();

            let restarted_scan_status = session
                .machine(1)
                .unwrap()
                .cartridge_e_reader_scan_status()
                .unwrap()
                .unwrap();
            assert!(restarted_scan_status.scan_enabled());
            assert_eq!(restarted_scan_status.scan_x(), 0);
            assert_eq!(restarted_scan_status.scan_y(), 0);
            assert!(restarted_scan_status.current_scanline_block_loaded());
            assert_eq!(restarted_scan_status.activated_scan_card_count(), 2);
            assert_eq!(restarted_scan_status.queued_scan_card_count(), 0);
            assert_eq!(restarted_scan_status.active_scan_card_scanline_block_count(), 1);
            assert_eq!(restarted_scan_status.remaining_scanline_block_count(), 0);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_machine_cartridge_e_reader_scan_enabled_refreshes_cached_load_report_after_consuming_a_queued_card() {
    std::thread::Builder::new()
        .name("emulation-session-program-e-reader-load-report-refresh-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(121);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"E-READER\0\0\0\0", b"PSAE", Some((0x0100, b"FLASH1M_V")));

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();
            session
                .update_machine_cartridge_state(1, None, &[&[0x12, 0x34]])
                .unwrap();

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

            session
                .set_machine_cartridge_e_reader_scan_enabled(1, true)
                .unwrap();

            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .cartridge_queued_e_reader_scan_card_count()
                    .unwrap(),
                0
            );
            assert_eq!(
                session
                    .machine_load_report(1)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                0
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_refreshes_cached_load_report_after_underlying_machine_media_state_drift() {
    std::thread::Builder::new()
        .name("emulation-session-program-step-load-report-resync-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(122);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"E-READER\0\0\0\0", b"PSAE", Some((0x0100, b"FLASH1M_V")));

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();
            session
                .update_machine_cartridge_state(1, None, &[&[0x12, 0x34]])
                .unwrap();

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

            session
                .machine_mut(1)
                .unwrap()
                .set_cartridge_e_reader_scan_enabled(true)
                .unwrap();

            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .cartridge_queued_e_reader_scan_card_count()
                    .unwrap(),
                0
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

            session.step(1).unwrap();

            assert_eq!(
                session
                    .machine_load_report(1)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                0
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn current_machine_load_report_reads_live_media_state_before_step_refresh_runs() {
    std::thread::Builder::new()
        .name("emulation-session-program-live-load-report-read-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(124);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"E-READER\0\0\0\0", b"PSAE", Some((0x0100, b"FLASH1M_V")));

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();
            session
                .update_machine_cartridge_state(1, None, &[&[0x12, 0x34]])
                .unwrap();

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

            session
                .machine_mut(1)
                .unwrap()
                .set_cartridge_e_reader_scan_enabled(true)
                .unwrap();

            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .cartridge_queued_e_reader_scan_card_count()
                    .unwrap(),
                0
            );
            assert_eq!(
                session
                    .current_machine_load_report(1)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                0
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
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_refreshes_cached_load_report_after_underlying_machine_hardware_provisioning_drift() {
    std::thread::Builder::new()
        .name("emulation-session-program-step-hardware-report-resync-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(123);
            let mut session = GbaLinkedSession::new(session_id, 1).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"LIGHT SLOT\0\0", b"LGT1", None);

            session
                .load_machine_program(0, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();

            assert!(
                !session
                    .machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .provisioned_light_sensor()
            );

            session
                .machine_mut(0)
                .unwrap()
                .provision_cartridge_light_sensor(true)
                .unwrap();

            assert!(
                session
                    .machine(0)
                    .unwrap()
                    .cartridge_provisioned_light_sensor()
                    .unwrap()
            );
            assert!(
                !session
                    .machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .provisioned_light_sensor()
            );

            session.step(1).unwrap();

            assert!(
                session
                    .machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .provisioned_light_sensor()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn update_machine_cartridge_state_refreshes_only_the_requested_console_load_report_for_save_bytes() {
    std::thread::Builder::new()
        .name("emulation-session-program-load-save-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(110);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"SAVE SLOT\0\0\0", b"SAV1", Some((0x0120, b"SRAM_V")));
            let replacement_cartridge_save_bytes = vec![0xA5; 0x0000_8000];

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();

            let refreshed_load_report = session
                .update_machine_cartridge_state(1, Some(&replacement_cartridge_save_bytes), &[])
                .unwrap();

            assert!(session.machine_load_report(0).unwrap().is_none());
            assert_eq!(refreshed_load_report.boot_path(), GbaMachineBootPath::SkipBios);
            assert_eq!(
                session.machine(1).unwrap().cartridge_save_bytes().unwrap(),
                Some(replacement_cartridge_save_bytes)
            );
            assert_eq!(session.machine_load_report(1).unwrap().unwrap(), &refreshed_load_report);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn load_machine_program_rejects_replacement_while_a_linked_serial_transfer_is_active() {
    std::thread::Builder::new()
        .name("emulation-session-program-load-busy-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut session = GbaLinkedSession::new(SessionId(103), 2).unwrap();
            let replacement_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"BUSY SLOT\0\0\0", b"BSY1", Some((0x0100, b"FLASH1M_V")));

            configure_normal_8_primary_port(&mut session, 0, 0x11, 0x4082);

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
            configure_normal_8_primary_port(&mut session, 0, 0x11, 0x4082);

            let queue_error = session
                .update_machine_cartridge_state(1, None, &[&[0x12, 0x34, 0x56]])
                .unwrap_err();

            assert_eq!(
                queue_error.message(),
                "gba linked session cannot replace machine 1 while 1 attached console remain in an active linked serial transfer"
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .cartridge_queued_e_reader_scan_card_count()
                    .unwrap(),
                0
            );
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
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .cartridge_queued_e_reader_scan_card_count()
                    .unwrap(),
                0
            );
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
            configure_normal_8_primary_port(&mut session, 0, 0x11, 0x4082);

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
