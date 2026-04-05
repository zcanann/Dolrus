use super::super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_normal_transfer_mode_mismatches_before_machine_state_advances() {
    let session_id = SessionId(29);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_8_port(&mut session, 1, 0x55, 0x4000);

    let step_error = session.step(128).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot coordinate an active Normal32 transfer because machine 1 is configured for Normal8"
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal32 {
            send_data: 0x1122_3344,
            remaining_cycle_count: 256,
            total_cycle_count: 256,
        })
    );
}

#[test]
fn step_rejects_secondary_started_normal_transfers_before_machine_state_advances() {
    let session_id = SessionId(30);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4000);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4082);

    let step_error = session.step(64).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a linked Normal8 transfer because machine 1 became active before machine 0"
    );
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x22,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
}

#[test]
fn step_rejects_fourth_machine_started_normal_transfers_before_machine_0_state_advances() {
    let mut session = build_four_machine_prepared_normal_8_start_session(SessionId(181));

    session.write_serial_control(0, 0x4000).unwrap();
    session.write_serial_control(3, 0x4082).unwrap();

    let step_error = session.step(64).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a linked Normal8 transfer because machine 3 became active before machine 0"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(
        session.machine(3).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x44,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
}

#[test]
fn step_rejects_partially_started_normal_transfers_before_start_propagation() {
    let session_id = SessionId(141);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
    session.activate_secondary_normal_transfer(1, 64).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed 2 active Normal8 transfers across 3 attached machines; expected either only machine 0 to be active before propagation or all machines to be active after propagation"
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x11,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x22,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fourth_machine_partially_started_normal_transfers_before_start_propagation() {
    let mut session = build_four_machine_prepared_normal_8_start_session(SessionId(182));

    session.activate_secondary_normal_transfer(3, 64).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed 2 active Normal8 transfers across 4 attached machines; expected either only machine 0 to be active before propagation or all machines to be active after propagation"
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x11,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(
        session.machine(3).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x44,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
}

#[test]
fn step_rejects_primary_normal_transfer_start_after_machine_0_advanced_its_countdown() {
    let session_id = SessionId(106);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

    assert!(!session.advance_serial_transfer_cycles(0, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a linked Normal8 transfer start after machine 0 has already advanced its countdown"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8), 63);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_primary_normal_32_transfer_start_after_machine_0_advanced_its_countdown() {
    let session_id = SessionId(237);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

    assert!(!session.advance_serial_transfer_cycles(0, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a linked Normal32 transfer start after machine 0 has already advanced its countdown"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 255);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}
