use super::super::super::gba_linked_session_test_support::*;

pub(super) fn build_active_multiplayer_tracking_validation_session(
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

pub(super) fn run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(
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

pub(super) fn run_multiplayer_out_of_range_device_id_when_all_transfers_are_already_active_before_tracking_test(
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

pub(super) fn run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(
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
