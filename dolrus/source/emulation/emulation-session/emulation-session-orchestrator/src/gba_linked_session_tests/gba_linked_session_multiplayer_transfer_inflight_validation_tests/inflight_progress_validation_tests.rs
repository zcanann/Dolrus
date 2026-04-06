use super::super::gba_linked_session_test_support::*;
use super::shared::*;
use super::{FOUR_MACHINE_SEND_DATA, THREE_MACHINE_SEND_DATA, TWO_MACHINE_SEND_DATA};

#[test]
fn step_rejects_diverged_multiplayer_remaining_cycle_counts_after_propagation() {
    run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(SessionId(113), &TWO_MACHINE_SEND_DATA, 1);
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
fn step_rejects_fourth_machine_diverged_multiplayer_remaining_cycle_counts_after_propagation() {
    run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(SessionId(171), &FOUR_MACHINE_SEND_DATA, 3);
}

#[test]
fn step_rejects_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    run_secondary_multiplayer_mode_switch_inflight_validation_test(SessionId(33), &TWO_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_second_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress_in_three_machine_sessions() {
    run_secondary_multiplayer_mode_switch_inflight_validation_test(SessionId(243), &THREE_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_second_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress_in_four_machine_sessions() {
    run_secondary_multiplayer_mode_switch_inflight_validation_test(SessionId(244), &FOUR_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_third_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    run_secondary_multiplayer_mode_switch_inflight_validation_test(SessionId(152), &THREE_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_fourth_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    run_secondary_multiplayer_mode_switch_inflight_validation_test(SessionId(155), &FOUR_MACHINE_SEND_DATA, 3);
}

#[test]
fn step_rejects_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    run_secondary_multiplayer_partial_clear_before_completion_validation_test(SessionId(122), &TWO_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_second_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them_in_three_machine_sessions() {
    run_secondary_multiplayer_partial_clear_before_completion_validation_test(SessionId(245), &THREE_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_second_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them_in_four_machine_sessions() {
    run_secondary_multiplayer_partial_clear_before_completion_validation_test(SessionId(246), &FOUR_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_third_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    run_secondary_multiplayer_partial_clear_before_completion_validation_test(SessionId(153), &THREE_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_fourth_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    run_secondary_multiplayer_partial_clear_before_completion_validation_test(SessionId(159), &FOUR_MACHINE_SEND_DATA, 3);
}

#[test]
fn step_rejects_fully_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    run_fully_cleared_multiplayer_transfer_before_owner_completion_validation_test(SessionId(123), &TWO_MACHINE_SEND_DATA);
}

#[test]
fn step_rejects_fully_cleared_three_machine_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    run_fully_cleared_multiplayer_transfer_before_owner_completion_validation_test(SessionId(154), &THREE_MACHINE_SEND_DATA);
}

#[test]
fn step_rejects_fully_cleared_four_machine_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    run_fully_cleared_multiplayer_transfer_before_owner_completion_validation_test(SessionId(160), &FOUR_MACHINE_SEND_DATA);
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

fn run_secondary_multiplayer_mode_switch_inflight_validation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    switched_machine_index: usize,
) {
    let mut session = build_multiplayer_inflight_validation_session(session_id, send_data_values);

    session
        .write_serial_mode_control(switched_machine_index, 0xC000)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {switched_machine_index} switch serial mode from Multiplayer to JoyBus while a linked Multiplayer transfer was in progress"
        )
    );
}

fn run_secondary_multiplayer_partial_clear_before_completion_validation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    cleared_machine_index: usize,
) {
    let mut session = build_multiplayer_inflight_validation_session(session_id, send_data_values);

    session
        .finish_serial_transfer(
            cleared_machine_index,
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: build_multiplayer_received_data(send_data_values),
            },
            None,
        )
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed only {} of {} attached machines still reporting an in-flight Multiplayer transfer before the session owner completed it",
            send_data_values.len() - 1,
            send_data_values.len()
        )
    );

    for machine_index in 0..send_data_values.len() {
        let expected_active_transfer = machine_index != cleared_machine_index;
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .is_some(),
            expected_active_transfer
        );
    }
}

fn run_fully_cleared_multiplayer_transfer_before_owner_completion_validation_test(
    session_id: SessionId,
    send_data_values: &[u16],
) {
    let mut session = build_multiplayer_inflight_validation_session(session_id, send_data_values);

    for machine_index in 0..send_data_values.len() {
        session
            .finish_serial_transfer(
                machine_index,
                emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                    received_data: build_multiplayer_received_data(send_data_values),
                },
                None,
            )
            .unwrap();
    }

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Multiplayer transfer disappear before the session owner completed it"
    );

    for machine_index in 0..send_data_values.len() {
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap(),
            None
        );
    }
}
