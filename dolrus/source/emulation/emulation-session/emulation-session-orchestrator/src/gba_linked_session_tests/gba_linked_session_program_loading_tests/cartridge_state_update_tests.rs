use super::super::gba_linked_session_test_support::*;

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
            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 1);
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
            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 2);
            assert!(!cartridge_hardware_state.e_reader_scan_enabled());
            assert_eq!(cartridge_hardware_state.e_reader_scan_x(), 0);
            assert_eq!(cartridge_hardware_state.e_reader_scan_y(), 0);
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 2);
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

            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(!cartridge_hardware_state.e_reader_scan_enabled());
            assert_eq!(cartridge_hardware_state.e_reader_scan_x(), 210);
            assert_eq!(cartridge_hardware_state.e_reader_scan_y(), 0);
            assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 1);
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
            assert_eq!(cartridge_hardware_state.e_reader_active_scan_card_scanline_block_count(), 1);
            assert_eq!(cartridge_hardware_state.e_reader_remaining_scanline_block_count(), 0);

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

            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(!cartridge_hardware_state.e_reader_scan_enabled());
            assert_eq!(cartridge_hardware_state.e_reader_scan_x(), 210);
            assert_eq!(cartridge_hardware_state.e_reader_scan_y(), 0);
            assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 1);
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 1);
            assert_eq!(cartridge_hardware_state.e_reader_active_scan_card_scanline_block_count(), 1);
            assert_eq!(cartridge_hardware_state.e_reader_remaining_scanline_block_count(), 0);

            session
                .set_machine_cartridge_e_reader_scan_enabled(1, true)
                .unwrap();

            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(cartridge_hardware_state.e_reader_scan_enabled());
            assert_eq!(cartridge_hardware_state.e_reader_scan_x(), 0);
            assert_eq!(cartridge_hardware_state.e_reader_scan_y(), 0);
            assert!(cartridge_hardware_state.e_reader_current_scanline_block_loaded());
            assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 2);
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
            assert_eq!(cartridge_hardware_state.e_reader_active_scan_card_scanline_block_count(), 1);
            assert_eq!(cartridge_hardware_state.e_reader_remaining_scanline_block_count(), 0);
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

            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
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
fn update_machine_cartridge_state_reloads_rtc_backed_persistent_save_bytes_without_reloading_the_machine() {
    std::thread::Builder::new()
        .name("emulation-session-program-load-rtc-save-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(125);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"RTC SLOT\0\0\0\0", b"RTC1", Some((0x0100, b"FLASH1M_V")));
            let initial_cartridge_save_bytes = vec![0xFF; 0x0002_0000];
            let replacement_rtc_time_bytes = [0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x01];
            let replacement_cartridge_save_bytes = build_test_persistent_rtc_save_bytes(0x0002_0000, 0x40, replacement_rtc_time_bytes, 0x0000_1234);

            let mut cartridge_rom_bytes = cartridge_rom_bytes;
            cartridge_rom_bytes[0x0120..0x0128].copy_from_slice(b"SIIRTC_V");

            session
                .load_machine_program(
                    1,
                    GbaProgramLoadRequest::new()
                        .with_cartridge_rom_bytes(&cartridge_rom_bytes)
                        .with_cartridge_save_bytes(&initial_cartridge_save_bytes),
                )
                .unwrap();

            let refreshed_load_report = session
                .update_machine_cartridge_state(1, Some(&replacement_cartridge_save_bytes), &[])
                .unwrap();

            assert!(session.machine_load_report(0).unwrap().is_none());
            assert_eq!(refreshed_load_report.boot_path(), GbaMachineBootPath::SkipBios);
            assert!(
                refreshed_load_report
                    .cartridge_metadata()
                    .unwrap()
                    .provisioned_rtc_backed_gpio()
            );
            assert_eq!(
                session.machine(1).unwrap().cartridge_save_bytes().unwrap(),
                Some(replacement_cartridge_save_bytes)
            );
            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(cartridge_hardware_state.provisioned_rtc_gpio());
            assert_eq!(cartridge_hardware_state.rtc_control(), Some(0x40));
            assert_eq!(cartridge_hardware_state.rtc_time_bytes(), Some(replacement_rtc_time_bytes));
            assert_eq!(session.machine_load_report(1).unwrap().unwrap(), &refreshed_load_report);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_advances_rtc_backed_persistent_save_bytes_for_loaded_cartridges() {
    const GBA_RTC_SECOND_CYCLE_COUNT: u32 = 16_777_216;

    std::thread::Builder::new()
        .name("emulation-session-program-step-rtc-save-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(126);
            let initial_rtc_time_bytes = [0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x00];
            let advanced_rtc_time_bytes = [0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x01];
            let initial_cartridge_save_bytes = build_test_persistent_rtc_save_bytes(0x0002_0000, 0x40, initial_rtc_time_bytes, 0);
            let expected_advanced_cartridge_save_bytes = build_test_persistent_rtc_save_bytes(0x0002_0000, 0x40, advanced_rtc_time_bytes, 0);

            let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"RTC STEP\0\0\0\0", b"RTC2", Some((0x0100, b"FLASH1M_V")));
            cartridge_rom_bytes[0x0120..0x0128].copy_from_slice(b"SIIRTC_V");

            let mut machine = GbaMachine::new().unwrap();
            machine.load_cartridge_rom_bytes(&cartridge_rom_bytes).unwrap();
            machine
                .load_cartridge_save_bytes(&initial_cartridge_save_bytes)
                .unwrap();

            let mut session = GbaLinkedSession::from_machines(session_id, vec![machine]).unwrap();

            assert_eq!(session.machine(0).unwrap().cartridge_save_bytes().unwrap(), Some(initial_cartridge_save_bytes));
            let initial_cartridge_hardware_state = session
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(initial_cartridge_hardware_state.rtc_time_bytes(), Some(initial_rtc_time_bytes));

            session.step(GBA_RTC_SECOND_CYCLE_COUNT).unwrap();

            let advanced_cartridge_hardware_state = session
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(advanced_cartridge_hardware_state.rtc_control(), Some(0x40));
            assert_eq!(advanced_cartridge_hardware_state.rtc_time_bytes(), Some(advanced_rtc_time_bytes));
            assert_eq!(
                session.machine(0).unwrap().cartridge_save_bytes().unwrap(),
                Some(expected_advanced_cartridge_save_bytes)
            );
            assert_eq!(session.machine_load_report(0).unwrap().unwrap().boot_path(), GbaMachineBootPath::SkipBios);
            assert!(
                session
                    .machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .provisioned_rtc_backed_gpio()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
