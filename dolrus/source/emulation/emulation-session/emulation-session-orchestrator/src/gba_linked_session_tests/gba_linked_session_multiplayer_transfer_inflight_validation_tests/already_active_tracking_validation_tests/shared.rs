use super::super::super::gba_linked_session_test_support::*;
use super::super::shared::*;

pub(super) fn run_multiplayer_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
    session_id: SessionId,
    send_data_values: &[u16],
    diverged_machine_index: usize,
) {
    let mut session = build_active_multiplayer_start_tracking_validation_session(session_id, send_data_values);

    let expected_remaining_cycle_count = active_multiplayer_remaining_cycle_count(session.machine(0).unwrap());

    assert!(
        !session
            .advance_serial_transfer_cycles(diverged_machine_index, 1)
            .unwrap()
    );

    let step_error = session.step(0).unwrap_err();
    let (expected_mismatched_machine_index, expected_error_remaining_cycle_count, actual_error_remaining_cycle_count) = if diverged_machine_index == 0 {
        (1, expected_remaining_cycle_count - 1, expected_remaining_cycle_count)
    } else {
        (diverged_machine_index, expected_remaining_cycle_count, expected_remaining_cycle_count - 1)
    };

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine {expected_mismatched_machine_index} to expose multiplayer remaining cycle count {expected_error_remaining_cycle_count}, but found {actual_error_remaining_cycle_count}"
        )
    );

    for machine_index in 0..send_data_values.len() {
        let expected_machine_remaining_cycle_count = if machine_index == diverged_machine_index {
            expected_remaining_cycle_count - 1
        } else {
            expected_remaining_cycle_count
        };

        assert_eq!(
            active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
            expected_machine_remaining_cycle_count
        );
    }
}

pub(super) fn run_multiplayer_connected_device_count_drift_when_all_transfers_start_active_before_tracking_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
) {
    let mut session = build_active_multiplayer_start_tracking_validation_session(session_id, send_data_values);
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

pub(super) fn run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    duplicated_device_id: u8,
) {
    let mut session = build_active_multiplayer_start_tracking_validation_session(session_id, send_data_values);

    assert_eq!(
        session
            .set_serial_multiplayer_device_id(mutated_machine_index, duplicated_device_id)
            .unwrap(),
        duplicated_device_id
    );

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!("gba linked session observed duplicate multiplayer device id {duplicated_device_id} while coordinating already-active multiplayer transfers")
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

pub(super) fn run_multiplayer_out_of_range_device_id_when_all_transfers_start_active_before_tracking_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    out_of_range_device_id: u8,
) {
    let mut session = build_active_multiplayer_start_tracking_validation_session(session_id, send_data_values);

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
            "gba linked session observed multiplayer device id {out_of_range_device_id} outside the {} attached machines while coordinating already-active multiplayer transfers",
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
