use super::super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_multiplayer_transfers_when_attached_topology_drifted() {
    let session_id = SessionId(32);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.set_serial_connected_device_count(1, 0).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected connected device count 1 for 2 attached machines before propagating a multiplayer transfer start, but machine 1 reported 0"
    );
}

#[test]
fn step_rejects_second_machine_multiplayer_topology_drift_before_start_propagation_in_three_machine_sessions() {
    run_multiplayer_topology_drift_before_start_propagation_test(SessionId(254), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_second_machine_multiplayer_topology_drift_before_start_propagation_in_four_machine_sessions() {
    run_multiplayer_topology_drift_before_start_propagation_test(SessionId(255), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_third_machine_multiplayer_topology_drift_before_start_propagation() {
    run_multiplayer_topology_drift_before_start_propagation_test(SessionId(227), &[0x1111, 0x2222, 0x3333], 2);
}

#[test]
fn step_rejects_fourth_machine_multiplayer_topology_drift_before_start_propagation() {
    run_multiplayer_topology_drift_before_start_propagation_test(SessionId(176), &[0x1111, 0x2222, 0x3333, 0x4444], 3);
}

#[test]
fn step_rejects_secondary_started_multiplayer_transfers_before_machine_0() {
    let session_id = SessionId(122);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2002);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();
    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a multiplayer transfer start because no active machine 0 transfer was found"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 1,
            device_id: 1,
            send_data: 0x2222,
            remaining_cycle_count: expected_cycle_count,
            total_cycle_count: expected_cycle_count,
        })
    );
}

#[test]
fn step_rejects_primary_multiplayer_transfer_start_after_machine_0_advanced_its_countdown() {
    let session_id = SessionId(123);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

    assert!(!session.advance_serial_transfer_cycles(0, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a multiplayer transfer start after machine 0 has already advanced its countdown"
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
        active_multiplayer_cycle_count(session.machine(0).unwrap()) - 1
    );
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_duplicate_multiplayer_device_ids_before_start_propagation() {
    let session_id = SessionId(124);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    assert_eq!(session.set_serial_multiplayer_device_id(1, 0).unwrap(), 0);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed duplicate multiplayer device id 0 while propagating a transfer start"
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        0
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        0
    );
}

#[test]
fn step_rejects_second_machine_duplicate_multiplayer_device_ids_before_start_propagation_in_three_machine_sessions() {
    run_duplicate_multiplayer_device_id_before_start_propagation_test(SessionId(256), &[0x1111, 0x2222, 0x3333], 1, 0);
}

#[test]
fn step_rejects_second_machine_duplicate_multiplayer_device_ids_before_start_propagation_in_four_machine_sessions() {
    run_duplicate_multiplayer_device_id_before_start_propagation_test(SessionId(257), &[0x1111, 0x2222, 0x3333, 0x4444], 1, 0);
}

#[test]
fn step_rejects_third_machine_duplicate_multiplayer_device_ids_before_start_propagation() {
    run_duplicate_multiplayer_device_id_before_start_propagation_test(SessionId(162), &[0x1111, 0x2222, 0x3333], 2, 1);
}

#[test]
fn step_rejects_out_of_range_multiplayer_device_ids_before_start_propagation() {
    let session_id = SessionId(125);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    assert_eq!(session.set_serial_multiplayer_device_id(1, 2).unwrap(), 2);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed multiplayer device id 2 outside the 2 attached machines while propagating a transfer start"
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        2
    );
}

#[test]
fn step_rejects_second_machine_out_of_range_multiplayer_device_ids_before_start_propagation_in_three_machine_sessions() {
    run_out_of_range_multiplayer_device_id_before_start_propagation_test(SessionId(258), &[0x1111, 0x2222, 0x3333], 1, 3);
}

#[test]
fn step_rejects_third_machine_out_of_range_multiplayer_device_ids_before_start_propagation() {
    run_out_of_range_multiplayer_device_id_before_start_propagation_test(SessionId(163), &[0x1111, 0x2222, 0x3333], 2, 3);
}

#[test]
fn step_rejects_fourth_machine_duplicate_multiplayer_device_ids_before_start_propagation() {
    run_duplicate_multiplayer_device_id_before_start_propagation_test(SessionId(169), &[0x1111, 0x2222, 0x3333, 0x4444], 3, 2);
}

#[test]
fn step_rejects_partially_started_multiplayer_transfers_before_start_propagation() {
    let session_id = SessionId(126);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();
    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed 2 active multiplayer transfers across 3 attached machines before start propagation; expected only machine 0 to be active"
    );
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 1,
            send_data: 0x2222,
            remaining_cycle_count: expected_cycle_count,
            total_cycle_count: expected_cycle_count,
        })
    );
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_diverged_multiplayer_transfer_cycle_counts_before_start_propagation() {
    let session_id = SessionId(127);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2003);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);

    let master_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let diverged_machine_1_cycle_count = session
        .machine(1)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .configured_transfer_cycle_count()
        .unwrap();

    assert_ne!(diverged_machine_1_cycle_count, master_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine 1 to expose multiplayer transfer cycle count {master_cycle_count}, but found {diverged_machine_1_cycle_count}"
        )
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(diverged_machine_1_cycle_count)
    );
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_second_machine_diverged_multiplayer_transfer_cycle_counts_before_start_propagation_in_four_machine_sessions() {
    run_diverged_multiplayer_transfer_cycle_count_before_start_propagation_test(SessionId(259), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_fourth_machine_diverged_multiplayer_transfer_cycle_counts_before_start_propagation() {
    run_diverged_multiplayer_transfer_cycle_count_before_start_propagation_test(SessionId(178), &[0x1111, 0x2222, 0x3333, 0x4444], 3);
}

fn build_prepared_multiplayer_start_validation_session(
    session_id: SessionId,
    send_data_values: &[u16],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, send_data_values.len()).unwrap();

    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        let serial_control_value = if machine_index == 0 { 0x2082 } else { 0x2002 };
        configure_multiplayer_port(&mut session, machine_index, *send_data_value, serial_control_value);
    }

    session
}

fn run_multiplayer_topology_drift_before_start_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
) {
    let mut session = build_prepared_multiplayer_start_validation_session(session_id, send_data_values);
    let expected_connected_device_count = (send_data_values.len() - 1) as u8;
    let drifted_connected_device_count = expected_connected_device_count - 1;

    session
        .set_serial_connected_device_count(mutated_machine_index, drifted_connected_device_count)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected connected device count {expected_connected_device_count} for {} attached machines before propagating a multiplayer transfer start, but machine {mutated_machine_index} reported {drifted_connected_device_count}",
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

fn run_duplicate_multiplayer_device_id_before_start_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    duplicated_device_id: u8,
) {
    let mut session = build_prepared_multiplayer_start_validation_session(session_id, send_data_values);

    assert_eq!(
        session
            .set_serial_multiplayer_device_id(mutated_machine_index, duplicated_device_id)
            .unwrap(),
        duplicated_device_id
    );

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!("gba linked session observed duplicate multiplayer device id {duplicated_device_id} while propagating a transfer start")
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        duplicated_device_id
    );
}

fn run_out_of_range_multiplayer_device_id_before_start_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    out_of_range_device_id: u8,
) {
    let mut session = build_prepared_multiplayer_start_validation_session(session_id, send_data_values);

    assert_eq!(
        session
            .set_serial_multiplayer_device_id(mutated_machine_index, out_of_range_device_id)
            .unwrap(),
        out_of_range_device_id
    );

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed multiplayer device id {out_of_range_device_id} outside the {} attached machines while propagating a transfer start",
            send_data_values.len()
        )
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        out_of_range_device_id
    );
}

fn run_diverged_multiplayer_transfer_cycle_count_before_start_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
) {
    let mut session = build_prepared_multiplayer_start_validation_session(session_id, send_data_values);

    session
        .write_serial_control(mutated_machine_index, 0x2003)
        .unwrap();

    let master_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let diverged_cycle_count = session
        .machine(mutated_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .configured_transfer_cycle_count()
        .unwrap();

    assert_ne!(diverged_cycle_count, master_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine {mutated_machine_index} to expose multiplayer transfer cycle count {master_cycle_count}, but found {diverged_cycle_count}"
        )
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(diverged_cycle_count)
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .active_serial_transfer()
            .unwrap(),
        None
    );
}
