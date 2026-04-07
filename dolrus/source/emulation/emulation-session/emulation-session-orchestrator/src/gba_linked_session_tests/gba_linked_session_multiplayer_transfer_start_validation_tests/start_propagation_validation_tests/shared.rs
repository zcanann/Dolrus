use super::super::super::gba_linked_session_test_support::*;

pub(super) fn build_prepared_multiplayer_start_validation_session(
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

pub(super) fn run_multiplayer_topology_drift_before_start_propagation_test(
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

pub(super) fn run_duplicate_multiplayer_device_id_before_start_propagation_test(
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

pub(super) fn run_out_of_range_multiplayer_device_id_before_start_propagation_test(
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

pub(super) fn run_diverged_multiplayer_transfer_cycle_count_before_start_propagation_test(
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

pub(super) fn run_secondary_started_multiplayer_transfer_before_machine_0_test(
    session_id: SessionId,
    send_data_values: &[u16],
    started_machine_index: usize,
) {
    let mut session = GbaLinkedSession::new(session_id, send_data_values.len()).unwrap();

    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        configure_multiplayer_port(&mut session, machine_index, *send_data_value, 0x2002);
    }

    session
        .activate_secondary_multiplayer_transfer(started_machine_index)
        .unwrap();

    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(started_machine_index).unwrap());
    let expected_connected_device_count = (send_data_values.len() - 1) as u8;

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a multiplayer transfer start because no active machine 0 transfer was found"
    );

    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        let expected_transfer = if machine_index == started_machine_index {
            Some(GbaSerialTransferRequest::Multiplayer {
                connected_device_count: expected_connected_device_count,
                device_id: machine_index as u8,
                send_data: *send_data_value,
                remaining_cycle_count: expected_cycle_count,
                total_cycle_count: expected_cycle_count,
            })
        } else {
            None
        };

        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap(),
            expected_transfer
        );
    }
}

pub(super) fn run_partially_started_multiplayer_transfer_before_start_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    started_machine_index: usize,
) {
    let mut session = build_prepared_multiplayer_start_validation_session(session_id, send_data_values);
    let expected_connected_device_count = (send_data_values.len() - 1) as u8;

    session
        .activate_secondary_multiplayer_transfer(started_machine_index)
        .unwrap();

    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed 2 active multiplayer transfers across {} attached machines before start propagation; expected only machine 0 to be active",
            send_data_values.len()
        )
    );

    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        let expected_transfer = if machine_index == 0 || machine_index == started_machine_index {
            Some(GbaSerialTransferRequest::Multiplayer {
                connected_device_count: expected_connected_device_count,
                device_id: machine_index as u8,
                send_data: *send_data_value,
                remaining_cycle_count: expected_cycle_count,
                total_cycle_count: expected_cycle_count,
            })
        } else {
            None
        };

        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap(),
            expected_transfer
        );
    }
}
