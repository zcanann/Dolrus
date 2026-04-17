use super::super::gba_linked_session_test_support::*;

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

            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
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

            let cartridge_hardware_state = session
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(cartridge_hardware_state.provisioned_light_sensor());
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
