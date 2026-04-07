use super::super::super::gba_linked_session_multiplayer_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;
use super::super::{FOUR_MACHINE_SEND_DATA, THREE_MACHINE_SEND_DATA, TWO_MACHINE_SEND_DATA};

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
fn step_rejects_third_machine_mutated_multiplayer_send_data_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_multiplayer_send_data_mutation_after_zero_cycle_propagation_test(SessionId(525), &FOUR_MACHINE_SEND_DATA, 2, 0x6666);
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
