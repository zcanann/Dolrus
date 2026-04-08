use super::super::super::gba_linked_session_multiplayer_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;
use super::super::{FOUR_MACHINE_SEND_DATA, THREE_MACHINE_SEND_DATA, TWO_MACHINE_SEND_DATA};

#[test]
fn step_rejects_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    run_secondary_multiplayer_partial_clear_before_completion_validation_test(SessionId(122), &TWO_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_primary_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    run_secondary_multiplayer_partial_clear_before_completion_validation_test(SessionId(543), &TWO_MACHINE_SEND_DATA, 0);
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
fn step_rejects_third_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them_in_four_machine_sessions() {
    run_secondary_multiplayer_partial_clear_before_completion_validation_test(SessionId(527), &FOUR_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_fourth_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    run_secondary_multiplayer_partial_clear_before_completion_validation_test(SessionId(159), &FOUR_MACHINE_SEND_DATA, 3);
}

fn run_secondary_multiplayer_partial_clear_before_completion_validation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    cleared_machine_index: usize,
) {
    let mut session = build_multiplayer_inflight_validation_session(session_id, send_data_values);
    let ready_cycle_count = session
        .machine(cleared_machine_index)
        .unwrap()
        .active_serial_transfer()
        .unwrap()
        .unwrap()
        .remaining_cycle_count();

    assert!(
        session
            .advance_serial_transfer_cycles(cleared_machine_index, ready_cycle_count)
            .unwrap()
    );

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
