use super::super::gba_linked_session_test_support::*;
use super::shared::*;
use super::{FOUR_MACHINE_SEND_DATA, THREE_MACHINE_SEND_DATA, TWO_MACHINE_SEND_DATA};

#[test]
fn step_rejects_mutated_multiplayer_send_data_after_zero_cycle_propagation() {
    run_multiplayer_send_data_mutation_after_zero_cycle_propagation_test(SessionId(111), &TWO_MACHINE_SEND_DATA, 1, 0x9999);
}

#[test]
fn step_rejects_primary_mutated_multiplayer_send_data_after_zero_cycle_propagation() {
    run_multiplayer_send_data_mutation_after_zero_cycle_propagation_test(SessionId(121), &TWO_MACHINE_SEND_DATA, 0, 0x8888);
}

#[test]
fn step_rejects_third_machine_mutated_multiplayer_send_data_after_zero_cycle_propagation() {
    run_multiplayer_send_data_mutation_after_zero_cycle_propagation_test(SessionId(161), &THREE_MACHINE_SEND_DATA, 2, 0x4444);
}

#[test]
fn step_rejects_second_machine_mutated_multiplayer_send_data_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_multiplayer_send_data_mutation_after_zero_cycle_propagation_test(SessionId(231), &THREE_MACHINE_SEND_DATA, 1, 0x4444);
}

#[test]
fn step_rejects_second_machine_mutated_multiplayer_send_data_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_multiplayer_send_data_mutation_after_zero_cycle_propagation_test(SessionId(232), &FOUR_MACHINE_SEND_DATA, 1, 0x5555);
}

#[test]
fn step_rejects_fourth_machine_mutated_multiplayer_send_data_after_zero_cycle_propagation() {
    run_multiplayer_send_data_mutation_after_zero_cycle_propagation_test(SessionId(170), &FOUR_MACHINE_SEND_DATA, 3, 0x5555);
}

#[test]
fn step_rejects_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(SessionId(114), &TWO_MACHINE_SEND_DATA, 1);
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
fn step_rejects_fourth_machine_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(SessionId(173), &FOUR_MACHINE_SEND_DATA, 3);
}

#[test]
fn step_rejects_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation() {
    run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(SessionId(112), &TWO_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_second_machine_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(SessionId(239), &THREE_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_second_machine_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(SessionId(240), &FOUR_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_third_machine_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation() {
    run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(SessionId(163), &THREE_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation() {
    run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(SessionId(174), &FOUR_MACHINE_SEND_DATA, 3);
}

#[test]
fn step_rejects_mutated_multiplayer_ready_state_after_zero_cycle_propagation() {
    run_secondary_multiplayer_ready_state_mutation_after_zero_cycle_propagation_test(SessionId(135), &TWO_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_second_machine_mutated_multiplayer_ready_state_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_secondary_multiplayer_ready_state_mutation_after_zero_cycle_propagation_test(SessionId(241), &THREE_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_second_machine_mutated_multiplayer_ready_state_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_secondary_multiplayer_ready_state_mutation_after_zero_cycle_propagation_test(SessionId(242), &FOUR_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_third_machine_mutated_multiplayer_ready_state_after_zero_cycle_propagation() {
    run_secondary_multiplayer_ready_state_mutation_after_zero_cycle_propagation_test(SessionId(164), &THREE_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_fourth_machine_mutated_multiplayer_ready_state_after_zero_cycle_propagation() {
    run_secondary_multiplayer_ready_state_mutation_after_zero_cycle_propagation_test(SessionId(175), &FOUR_MACHINE_SEND_DATA, 3);
}

fn run_multiplayer_send_data_mutation_after_zero_cycle_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    mutated_send_data: u16,
) {
    let mut session = build_multiplayer_zero_cycle_propagated_validation_session(session_id, send_data_values);

    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let expected_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: (send_data_values.len() - 1) as u8,
        device_id: mutated_machine_index as u8,
        send_data: send_data_values[mutated_machine_index],
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: (send_data_values.len() - 1) as u8,
        device_id: mutated_machine_index as u8,
        send_data: mutated_send_data,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session
        .write_serial_multiplayer_send_data(mutated_machine_index, mutated_send_data)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {mutated_machine_index} mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_multiplayer_cycle_count(session.machine(mutated_machine_index).unwrap()),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_send_data(),
        mutated_send_data
    );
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

fn run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    restarted_machine_index: usize,
) {
    let mut session = build_multiplayer_zero_cycle_propagated_validation_session(session_id, send_data_values);

    session
        .write_serial_mode_control(restarted_machine_index, 0xC000)
        .unwrap();
    session
        .write_serial_mode_control(restarted_machine_index, 0x0000)
        .unwrap();
    session
        .write_serial_control(restarted_machine_index, 0x2082)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {restarted_machine_index} locally restart its in-flight Multiplayer transfer before the session owner completed it"
        )
    );

    for machine_index in 0..send_data_values.len() {
        assert_eq!(
            active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
            active_multiplayer_cycle_count(session.machine(machine_index).unwrap())
        );
    }
}

fn run_secondary_multiplayer_ready_state_mutation_after_zero_cycle_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
) {
    let mut session = build_multiplayer_zero_cycle_propagated_validation_session(session_id, send_data_values);

    for machine_index in 0..send_data_values.len() {
        assert!(
            session
                .machine(machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .multiplayer_ready()
        );
    }

    session
        .set_serial_multiplayer_ready(mutated_machine_index, false)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {mutated_machine_index} mutate its in-flight Multiplayer ready state from true to false before the session owner completed it"
        )
    );

    for machine_index in 0..send_data_values.len() {
        let expected_ready_state = machine_index != mutated_machine_index;
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .multiplayer_ready(),
            expected_ready_state
        );
    }
}
