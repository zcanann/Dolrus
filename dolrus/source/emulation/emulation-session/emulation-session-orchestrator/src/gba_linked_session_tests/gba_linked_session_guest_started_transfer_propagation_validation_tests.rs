use super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_mixed_guest_started_multiplayer_and_normal_8_transfers_after_machine_stepping() {
    run_mixed_guest_started_serial_mode_validation_test(
        "emulation-session-mixed-guest-start-multiplayer-normal-8-test",
        SessionId(634),
        build_serial_control_write_test_bios(0x2082),
        build_serial_control_write_test_bios(0x4082),
        |session| {
            configure_multiplayer_port(session, 0, 0x1111, 0x2000);
            configure_normal_8_port(session, 1, 0x22, 0x4000);
        },
        "gba linked session observed mixed active serial modes after machine stepping: machine 1 reported Normal8, but the active transfer mode is Multiplayer",
    );
}

#[test]
fn step_rejects_mixed_guest_started_normal_8_and_normal_32_transfers_after_machine_stepping() {
    run_mixed_guest_started_serial_mode_validation_test(
        "emulation-session-mixed-guest-start-normal-8-normal-32-test",
        SessionId(635),
        build_serial_control_write_test_bios(0x4082),
        build_serial_control_write_test_bios(0x5082),
        |session| {
            configure_normal_8_port(session, 0, 0x11, 0x4000);
            configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
        },
        "gba linked session observed mixed active serial modes after machine stepping: machine 1 reported Normal32, but the active transfer mode is Normal8",
    );
}

fn run_mixed_guest_started_serial_mode_validation_test<ConfigureSession>(
    thread_name: &str,
    session_id: SessionId,
    machine_0_bios: Vec<u8>,
    machine_1_bios: Vec<u8>,
    configure_session: ConfigureSession,
    expected_error_message: &str,
) where
    ConfigureSession: FnOnce(&mut GbaLinkedSession) + Send + 'static,
{
    let thread_name = thread_name.to_owned();
    let expected_error_message = expected_error_message.to_owned();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let load_requests = vec![
                GbaProgramLoadRequest::new().with_bios_bytes(&machine_0_bios),
                GbaProgramLoadRequest::new().with_bios_bytes(&machine_1_bios),
            ];
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();
            configure_session(&mut session);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(step_error.message(), expected_error_message);
        })
        .unwrap()
        .join()
        .unwrap();
}
