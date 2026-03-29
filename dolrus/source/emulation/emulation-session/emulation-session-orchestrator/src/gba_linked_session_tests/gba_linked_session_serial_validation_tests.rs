use super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    let session_id = SessionId(33);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    session.step(1).unwrap();

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_mode_control(0xC000)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 switch serial mode from Multiplayer to JoyBus while a linked Multiplayer transfer was in progress"
    );
}

#[test]
fn step_rejects_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    let session_id = SessionId(124);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);
    session.step(1).unwrap();

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_mode_control(0xC000)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 switch serial mode from Normal32 to JoyBus while a linked Normal32 transfer was in progress"
    );
}

#[test]
fn step_rejects_cleared_linked_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(34);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);
    session.step(1).unwrap();

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x4000)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 1 of 2 attached machines still reporting an in-flight Normal8 transfer before the session owner completed it"
    );
}

#[test]
fn step_rejects_fully_cleared_linked_normal_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(125);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);
    session.step(1).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_control(0x4002)
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x4000)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Normal8 transfer disappear before the session owner completed it"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(122);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    session.step(1).unwrap();

    session
        .machine_mut(1)
        .unwrap()
        .finish_serial_transfer(
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0xFFFF, 0xFFFF],
            },
            None,
        )
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 1 of 2 attached machines still reporting an in-flight Multiplayer transfer before the session owner completed it"
    );
    assert!(
        session
            .machine(0)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fully_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(123);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    session.step(1).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .finish_serial_transfer(
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0xFFFF, 0xFFFF],
            },
            None,
        )
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .finish_serial_transfer(
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0xFFFF, 0xFFFF],
            },
            None,
        )
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Multiplayer transfer disappear before the session owner completed it"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_unsupported_uart_activity_before_machine_state_advances() {
    let session_id = SessionId(36);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0x0000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_control(0x3000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_normal_8_data(0x7A)
        .unwrap();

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

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0x81FF)
        .unwrap();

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
