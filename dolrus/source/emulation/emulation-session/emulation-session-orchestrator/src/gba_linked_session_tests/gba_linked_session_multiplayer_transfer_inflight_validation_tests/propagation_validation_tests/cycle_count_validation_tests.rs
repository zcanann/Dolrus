use super::super::super::gba_linked_session_multiplayer_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;
use super::super::{FOUR_MACHINE_SEND_DATA, THREE_MACHINE_SEND_DATA, TWO_MACHINE_SEND_DATA};

#[test]
fn step_rejects_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(SessionId(114), &TWO_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_primary_machine_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(SessionId(544), &TWO_MACHINE_SEND_DATA, 0);
}

#[test]
fn step_rejects_second_machine_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(SessionId(237), &THREE_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_second_machine_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(SessionId(238), &FOUR_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_third_machine_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(SessionId(162), &THREE_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_third_machine_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(SessionId(523), &FOUR_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_fourth_machine_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(SessionId(173), &FOUR_MACHINE_SEND_DATA, 3);
}

fn run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    reconfigured_machine_index: usize,
) {
    let mut session = build_multiplayer_zero_cycle_propagated_validation_session(session_id, send_data_values);

    let initial_machine_state = session
        .machine(reconfigured_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let expected_transfer_cycle_count = initial_machine_state.configured_transfer_cycle_count().unwrap();
    let expected_transfer_generation = initial_machine_state.active_transfer_generation().unwrap();

    session
        .write_serial_control(reconfigured_machine_index, 0x2003)
        .unwrap();

    let reconfigured_machine_state = session
        .machine(reconfigured_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(reconfigured_machine_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_multiplayer_cycle_count(session.machine(reconfigured_machine_index).unwrap()),
        expected_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {reconfigured_machine_index} mutate its in-flight Multiplayer transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_multiplayer_cycle_count(session.machine(reconfigured_machine_index).unwrap()),
        expected_transfer_cycle_count
    );
    assert_eq!(
        session
            .machine(reconfigured_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );
}
