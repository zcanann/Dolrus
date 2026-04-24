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

#[test]
fn single_machine_step_tolerates_unsupported_uart_activity() {
    let session_id = SessionId(38);
    let mut session = GbaLinkedSession::new(session_id, 1).unwrap();

    session.write_serial_mode_control(0, 0x0000).unwrap();
    session.write_serial_control(0, 0x3000).unwrap();
    session.write_serial_normal_8_data(0, 0x7A).unwrap();

    session.step(0).unwrap();
    let uart_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(uart_state.mode(), GbaSerialMode::Uart);
    assert_eq!(uart_state.normal_8_data(), 0x7A);
    assert!(uart_state.uart_activity_pending());
    assert_eq!(uart_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::Uart));
}

#[test]
fn single_machine_step_tolerates_unsupported_gpio_activity() {
    let session_id = SessionId(39);
    let mut session = GbaLinkedSession::new(session_id, 1).unwrap();

    session.write_serial_mode_control(0, 0x81FF).unwrap();

    session.step(0).unwrap();
    let gpio_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(gpio_state.mode(), GbaSerialMode::Gpio);
    assert!(gpio_state.gpio_activity_pending());
    assert_eq!(gpio_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::Gpio));
}

#[test]
fn single_machine_step_tolerates_active_normal_8_transfer() {
    let session_id = SessionId(40);
    let mut session = GbaLinkedSession::new(session_id, 1).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4000);

    session.step(1).unwrap();

    let serial_state = session.machine(0).unwrap().serial_port_state().unwrap();
    assert_eq!(serial_state.mode(), GbaSerialMode::Normal8);
}
