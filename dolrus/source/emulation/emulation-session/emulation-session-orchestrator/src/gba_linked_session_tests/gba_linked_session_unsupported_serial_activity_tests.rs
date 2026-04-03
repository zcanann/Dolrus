use super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_unsupported_uart_activity_before_machine_state_advances() {
    let session_id = SessionId(36);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session.write_serial_mode_control(0, 0x0000).unwrap();
    session.write_serial_control(0, 0x3000).unwrap();
    session.write_serial_normal_8_data(0, 0x7A).unwrap();

    let step_error = session.step(0).unwrap_err();
    let uart_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot coordinate unsupported Uart serial activity on machine 0"
    );
    assert_eq!(uart_state.mode(), GbaSerialMode::Uart);
    assert_eq!(uart_state.normal_8_data(), 0x7A);
    assert!(uart_state.uart_activity_pending());
    assert_eq!(uart_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::Uart));
}

#[test]
fn step_rejects_unsupported_gpio_activity_before_machine_state_advances() {
    let session_id = SessionId(37);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session.write_serial_mode_control(0, 0x81FF).unwrap();

    let step_error = session.step(0).unwrap_err();
    let gpio_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot coordinate unsupported Gpio serial activity on machine 0"
    );
    assert_eq!(gpio_state.mode(), GbaSerialMode::Gpio);
    assert!(gpio_state.gpio_activity_pending());
    assert_eq!(gpio_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::Gpio));
}
