use super::super::super::gba_linked_session_multiplayer_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;
use super::super::{FOUR_MACHINE_SEND_DATA, THREE_MACHINE_SEND_DATA, TWO_MACHINE_SEND_DATA};

#[test]
fn step_rejects_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation() {
    run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(SessionId(112), &TWO_MACHINE_SEND_DATA, 1);
}

#[test]
fn step_rejects_primary_machine_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation() {
    run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(SessionId(545), &TWO_MACHINE_SEND_DATA, 0);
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
fn step_rejects_third_machine_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(SessionId(524), &FOUR_MACHINE_SEND_DATA, 2);
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation() {
    run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(SessionId(174), &FOUR_MACHINE_SEND_DATA, 3);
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
