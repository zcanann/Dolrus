use super::super::super::gba_linked_session_multiplayer_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;
use super::super::{FOUR_MACHINE_SEND_DATA, THREE_MACHINE_SEND_DATA, TWO_MACHINE_SEND_DATA};

#[test]
fn step_rejects_diverged_multiplayer_remaining_cycle_counts_after_propagation() {
    run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(SessionId(113), &TWO_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_primary_machine_diverged_multiplayer_remaining_cycle_counts_after_propagation() {
    run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(SessionId(541), &TWO_MACHINE_SEND_DATA, 0);
}

#[test]
fn step_rejects_second_machine_diverged_multiplayer_remaining_cycle_counts_after_propagation_in_three_machine_sessions() {
    run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(SessionId(233), &THREE_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_second_machine_diverged_multiplayer_remaining_cycle_counts_after_propagation_in_four_machine_sessions() {
    run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(SessionId(234), &FOUR_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_third_machine_diverged_multiplayer_remaining_cycle_counts_after_propagation() {
    run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(SessionId(165), &THREE_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_third_machine_diverged_multiplayer_remaining_cycle_counts_after_propagation_in_four_machine_sessions() {
    run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(SessionId(526), &FOUR_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_fourth_machine_diverged_multiplayer_remaining_cycle_counts_after_propagation() {
    run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(SessionId(171), &FOUR_MACHINE_SEND_DATA, 3);
}

fn run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    diverged_machine_index: usize,
) {
    let mut session = build_multiplayer_inflight_validation_session(session_id, send_data_values);

    let expected_total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let expected_remaining_cycle_count = active_multiplayer_remaining_cycle_count(session.machine(0).unwrap());
    let expected_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: (send_data_values.len() - 1) as u8,
        device_id: diverged_machine_index as u8,
        send_data: send_data_values[diverged_machine_index],
        remaining_cycle_count: expected_remaining_cycle_count,
        total_cycle_count: expected_total_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: (send_data_values.len() - 1) as u8,
        device_id: diverged_machine_index as u8,
        send_data: send_data_values[diverged_machine_index],
        remaining_cycle_count: expected_remaining_cycle_count - 1,
        total_cycle_count: expected_total_cycle_count,
    };

    assert_eq!(expected_remaining_cycle_count, expected_total_cycle_count - 1);
    assert!(
        !session
            .advance_serial_transfer_cycles(diverged_machine_index, 1)
            .unwrap()
    );

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {diverged_machine_index} mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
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
