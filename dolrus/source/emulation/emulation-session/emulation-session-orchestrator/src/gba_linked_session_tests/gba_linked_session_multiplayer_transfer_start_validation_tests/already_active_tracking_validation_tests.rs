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
fn step_rejects_second_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(247), &[0x1111, 0x2222, 0x3333], 1, 0);
}

#[test]
fn step_rejects_second_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(248), &[0x1111, 0x2222, 0x3333, 0x4444], 1, 0);
}

#[test]
fn step_rejects_third_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(165), &[0x1111, 0x2222, 0x3333], 2, 1);
}

#[test]
fn step_rejects_fourth_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(229), &[0x1111, 0x2222, 0x3333, 0x4444], 3, 2);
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
fn step_rejects_second_machine_out_of_range_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(249), &[0x1111, 0x2222, 0x3333], 1, 3);
}

#[test]
fn step_rejects_third_machine_out_of_range_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(168), &[0x1111, 0x2222, 0x3333], 2, 3);
}

#[test]
fn step_rejects_second_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(SessionId(252), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_second_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(SessionId(253), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_third_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking() {
    run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(SessionId(231), &[0x1111, 0x2222, 0x3333], 2);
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
    run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(SessionId(180), &[0x1111, 0x2222, 0x3333, 0x4444], 3);
}

fn build_active_multiplayer_tracking_validation_session(
    session_id: SessionId,
    send_data_values: &[u16],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, send_data_values.len()).unwrap();

    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        let serial_control_value = if machine_index == 0 { 0x2082 } else { 0x2002 };
        configure_multiplayer_port(&mut session, machine_index, *send_data_value, serial_control_value);
    }

    for secondary_machine_index in 1..send_data_values.len() {
        session
            .activate_secondary_multiplayer_transfer(secondary_machine_index)
            .unwrap();
    }

    session
}

fn run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    duplicated_device_id: u8,
) {
    let mut session = build_active_multiplayer_tracking_validation_session(session_id, send_data_values);

    assert_eq!(
        session
            .set_serial_multiplayer_device_id(mutated_machine_index, duplicated_device_id)
            .unwrap(),
        duplicated_device_id
    );

    let step_error = session.step(0).unwrap_err();
    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(mutated_machine_index).unwrap());

    assert_eq!(
        step_error.message(),
        format!("gba linked session observed duplicate multiplayer device id {duplicated_device_id} while coordinating already-active multiplayer transfers")
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .active_serial_transfer()
            .unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: (send_data_values.len() - 1) as u8,
            device_id: duplicated_device_id,
            send_data: send_data_values[mutated_machine_index],
            remaining_cycle_count: expected_cycle_count,
            total_cycle_count: expected_cycle_count,
        })
    );
}

fn run_multiplayer_out_of_range_device_id_when_all_transfers_are_already_active_before_tracking_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    out_of_range_device_id: u8,
) {
    let mut session = build_active_multiplayer_tracking_validation_session(session_id, send_data_values);

    assert_eq!(
        session
            .set_serial_multiplayer_device_id(mutated_machine_index, out_of_range_device_id)
            .unwrap(),
        out_of_range_device_id
    );

    let step_error = session.step(0).unwrap_err();
    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(mutated_machine_index).unwrap());

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed multiplayer device id {out_of_range_device_id} outside the {} attached machines while coordinating already-active multiplayer transfers",
            send_data_values.len()
        )
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .active_serial_transfer()
            .unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: (send_data_values.len() - 1) as u8,
            device_id: out_of_range_device_id,
            send_data: send_data_values[mutated_machine_index],
            remaining_cycle_count: expected_cycle_count,
            total_cycle_count: expected_cycle_count,
        })
    );
}

fn run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
) {
    let mut session = build_active_multiplayer_tracking_validation_session(session_id, send_data_values);
    let expected_connected_device_count = (send_data_values.len() - 1) as u8;
    let drifted_connected_device_count = expected_connected_device_count - 1;

    session
        .set_serial_connected_device_count(mutated_machine_index, drifted_connected_device_count)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected connected device count {expected_connected_device_count} for {} attached machines while coordinating already-active multiplayer transfers, but machine {mutated_machine_index} reported {drifted_connected_device_count}",
            send_data_values.len()
        )
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .connected_device_count(),
        drifted_connected_device_count
    );
}
