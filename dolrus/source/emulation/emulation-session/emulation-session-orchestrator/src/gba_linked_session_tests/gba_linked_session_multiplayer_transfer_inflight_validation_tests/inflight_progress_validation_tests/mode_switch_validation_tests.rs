use super::super::super::gba_linked_session_multiplayer_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;
use super::super::{FOUR_MACHINE_SEND_DATA, THREE_MACHINE_SEND_DATA, TWO_MACHINE_SEND_DATA};

#[test]
fn step_rejects_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    run_secondary_multiplayer_mode_switch_inflight_validation_test(SessionId(33), &TWO_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_primary_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    run_secondary_multiplayer_mode_switch_inflight_validation_test(SessionId(542), &TWO_MACHINE_SEND_DATA, 0);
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
fn step_rejects_third_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress_in_four_machine_sessions() {
    run_secondary_multiplayer_mode_switch_inflight_validation_test(SessionId(528), &FOUR_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_fourth_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    run_secondary_multiplayer_mode_switch_inflight_validation_test(SessionId(155), &FOUR_MACHINE_SEND_DATA, 3);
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
