use super::super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(130);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();
    assert_eq!(session.set_serial_multiplayer_device_id(1, 0).unwrap(), 0);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed duplicate multiplayer device id 0 while coordinating already-active multiplayer transfers"
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 1,
            device_id: 0,
            send_data: 0x1111,
            remaining_cycle_count: active_multiplayer_cycle_count(session.machine(0).unwrap()),
            total_cycle_count: active_multiplayer_cycle_count(session.machine(0).unwrap()),
        })
    );
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 1,
            device_id: 0,
            send_data: 0x2222,
            remaining_cycle_count: active_multiplayer_cycle_count(session.machine(1).unwrap()),
            total_cycle_count: active_multiplayer_cycle_count(session.machine(1).unwrap()),
        })
    );
}

#[test]
fn step_rejects_third_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    let mut session = build_three_machine_active_multiplayer_start_session(SessionId(165));

    assert_eq!(session.set_serial_multiplayer_device_id(2, 1).unwrap(), 1);

    let step_error = session.step(0).unwrap_err();
    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(2).unwrap());

    assert_eq!(
        step_error.message(),
        "gba linked session observed duplicate multiplayer device id 1 while coordinating already-active multiplayer transfers"
    );
    assert_eq!(
        session.machine(2).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 1,
            send_data: 0x3333,
            remaining_cycle_count: expected_cycle_count,
            total_cycle_count: expected_cycle_count,
        })
    );
}

#[test]
fn step_rejects_fourth_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    let mut session = build_four_machine_active_multiplayer_start_session(SessionId(229));

    assert_eq!(session.set_serial_multiplayer_device_id(3, 2).unwrap(), 2);

    let step_error = session.step(0).unwrap_err();
    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(3).unwrap());

    assert_eq!(
        step_error.message(),
        "gba linked session observed duplicate multiplayer device id 2 while coordinating already-active multiplayer transfers"
    );
    assert_eq!(
        session.machine(3).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 3,
            device_id: 2,
            send_data: 0x4444,
            remaining_cycle_count: expected_cycle_count,
            total_cycle_count: expected_cycle_count,
        })
    );
}

#[test]
fn step_rejects_out_of_range_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(167);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();
    assert_eq!(session.set_serial_multiplayer_device_id(1, 2).unwrap(), 2);

    let step_error = session.step(0).unwrap_err();
    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(1).unwrap());

    assert_eq!(
        step_error.message(),
        "gba linked session observed multiplayer device id 2 outside the 2 attached machines while coordinating already-active multiplayer transfers"
    );
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 1,
            device_id: 2,
            send_data: 0x2222,
            remaining_cycle_count: expected_cycle_count,
            total_cycle_count: expected_cycle_count,
        })
    );
}

#[test]
fn step_rejects_third_machine_out_of_range_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    let mut session = build_three_machine_active_multiplayer_start_session(SessionId(168));

    assert_eq!(session.set_serial_multiplayer_device_id(2, 3).unwrap(), 3);

    let step_error = session.step(0).unwrap_err();
    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(2).unwrap());

    assert_eq!(
        step_error.message(),
        "gba linked session observed multiplayer device id 3 outside the 3 attached machines while coordinating already-active multiplayer transfers"
    );
    assert_eq!(
        session.machine(2).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 3,
            send_data: 0x3333,
            remaining_cycle_count: expected_cycle_count,
            total_cycle_count: expected_cycle_count,
        })
    );
}

#[test]
fn step_rejects_third_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking() {
    let mut session = build_three_machine_active_multiplayer_start_session(SessionId(231));

    session.set_serial_connected_device_count(2, 1).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected connected device count 2 for 3 attached machines while coordinating already-active multiplayer transfers, but machine 2 reported 1"
    );
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .connected_device_count(),
        1
    );
}

#[test]
fn step_rejects_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(131);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();
    session.set_serial_connected_device_count(1, 0).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected connected device count 1 for 2 attached machines while coordinating already-active multiplayer transfers, but machine 1 reported 0"
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .connected_device_count(),
        0
    );
}

#[test]
fn step_rejects_fourth_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking() {
    let mut session = build_four_machine_active_multiplayer_start_session(SessionId(180));

    session.set_serial_connected_device_count(3, 2).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected connected device count 3 for 4 attached machines while coordinating already-active multiplayer transfers, but machine 3 reported 2"
    );
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .connected_device_count(),
        2
    );
}
