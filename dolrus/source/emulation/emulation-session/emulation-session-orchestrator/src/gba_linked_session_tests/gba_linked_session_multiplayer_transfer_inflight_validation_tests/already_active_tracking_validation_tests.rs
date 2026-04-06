use super::super::gba_linked_session_test_support::*;
use super::shared::*;
use super::{FOUR_MACHINE_SEND_DATA, THREE_MACHINE_SEND_DATA, TWO_MACHINE_SEND_DATA};

#[test]
fn step_rejects_diverged_multiplayer_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    run_secondary_multiplayer_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(SessionId(128), &TWO_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_second_machine_diverged_multiplayer_remaining_cycle_counts_when_all_transfers_start_active_before_tracking_in_three_machine_sessions() {
    run_secondary_multiplayer_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(SessionId(235), &THREE_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_second_machine_diverged_multiplayer_remaining_cycle_counts_when_all_transfers_start_active_before_tracking_in_four_machine_sessions() {
    run_secondary_multiplayer_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(SessionId(236), &FOUR_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_third_machine_diverged_multiplayer_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    run_secondary_multiplayer_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(SessionId(166), &THREE_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_fourth_machine_diverged_multiplayer_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    run_secondary_multiplayer_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(SessionId(172), &FOUR_MACHINE_SEND_DATA, 3);
}

#[test]
fn step_rejects_multiplayer_connected_device_count_drift_when_all_transfers_start_active_before_tracking() {
    run_multiplayer_connected_device_count_drift_when_all_transfers_start_active_before_tracking_test(SessionId(228), &THREE_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_duplicate_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(229), &THREE_MACHINE_SEND_DATA, 2, 1);
}

#[test]
fn step_rejects_out_of_range_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(230), &THREE_MACHINE_SEND_DATA, 2, 3);
}

fn run_secondary_multiplayer_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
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

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine {diverged_machine_index} to expose multiplayer remaining cycle count {expected_remaining_cycle_count}, but found {}",
            expected_remaining_cycle_count - 1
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

fn run_multiplayer_connected_device_count_drift_when_all_transfers_start_active_before_tracking_test(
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

fn run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(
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

fn run_multiplayer_out_of_range_device_id_when_all_transfers_start_active_before_tracking_test(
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
