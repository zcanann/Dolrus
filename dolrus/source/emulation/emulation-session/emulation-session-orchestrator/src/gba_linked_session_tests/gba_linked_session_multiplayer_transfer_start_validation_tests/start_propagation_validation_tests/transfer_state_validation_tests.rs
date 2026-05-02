use super::super::super::gba_linked_session_test_support::*;
use super::shared::*;

#[test]
fn step_rejects_secondary_started_multiplayer_transfers_before_machine_0() {
    run_secondary_started_multiplayer_transfer_before_machine_0_test(SessionId(122), &[0x1111, 0x2222], 1);
}

#[test]
fn step_rejects_second_machine_started_multiplayer_transfers_before_machine_0_in_three_machine_sessions() {
    run_secondary_started_multiplayer_transfer_before_machine_0_test(SessionId(456), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_second_machine_started_multiplayer_transfers_before_machine_0_in_four_machine_sessions() {
    run_secondary_started_multiplayer_transfer_before_machine_0_test(SessionId(457), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_third_machine_started_multiplayer_transfers_before_machine_0() {
    run_secondary_started_multiplayer_transfer_before_machine_0_test(SessionId(458), &[0x1111, 0x2222, 0x3333], 2);
}

#[test]
fn step_rejects_third_machine_started_multiplayer_transfers_before_machine_0_in_four_machine_sessions() {
    run_secondary_started_multiplayer_transfer_before_machine_0_test(SessionId(459), &[0x1111, 0x2222, 0x3333, 0x4444], 2);
}

#[test]
fn step_rejects_fourth_machine_started_multiplayer_transfers_before_machine_0() {
    run_secondary_started_multiplayer_transfer_before_machine_0_test(SessionId(460), &[0x1111, 0x2222, 0x3333, 0x4444], 3);
}

#[test]
fn step_propagates_primary_multiplayer_transfer_start_after_machine_0_advanced_its_countdown() {
    let session_id = SessionId(123);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

    assert!(!session.advance_serial_transfer_cycles(0, 1).unwrap());

    let step_outcome = session.step(0).unwrap();

    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
        active_multiplayer_cycle_count(session.machine(0).unwrap()) - 1
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()),
        active_multiplayer_cycle_count(session.machine(1).unwrap()) - 1
    );
}

#[test]
fn step_propagates_primary_multiplayer_transfer_start_after_machine_0_advanced_its_countdown_in_three_machine_sessions() {
    run_primary_multiplayer_transfer_start_after_machine_0_advanced_its_countdown_test(SessionId(617), &[0x1111, 0x2222, 0x3333]);
}

#[test]
fn step_propagates_primary_multiplayer_transfer_start_after_machine_0_advanced_its_countdown_in_four_machine_sessions() {
    run_primary_multiplayer_transfer_start_after_machine_0_advanced_its_countdown_test(SessionId(618), &[0x1111, 0x2222, 0x3333, 0x4444]);
}

#[test]
fn step_rejects_partially_started_multiplayer_transfers_before_start_propagation() {
    run_partially_started_multiplayer_transfer_before_start_propagation_test(SessionId(126), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_second_machine_partially_started_multiplayer_transfers_before_start_propagation_in_four_machine_sessions() {
    run_partially_started_multiplayer_transfer_before_start_propagation_test(SessionId(461), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_third_machine_partially_started_multiplayer_transfers_before_start_propagation() {
    run_partially_started_multiplayer_transfer_before_start_propagation_test(SessionId(462), &[0x1111, 0x2222, 0x3333], 2);
}

#[test]
fn step_rejects_third_machine_partially_started_multiplayer_transfers_before_start_propagation_in_four_machine_sessions() {
    run_partially_started_multiplayer_transfer_before_start_propagation_test(SessionId(463), &[0x1111, 0x2222, 0x3333, 0x4444], 2);
}

#[test]
fn step_rejects_fourth_machine_partially_started_multiplayer_transfers_before_start_propagation() {
    run_partially_started_multiplayer_transfer_before_start_propagation_test(SessionId(464), &[0x1111, 0x2222, 0x3333, 0x4444], 3);
}

fn run_primary_multiplayer_transfer_start_after_machine_0_advanced_its_countdown_test(
    session_id: SessionId,
    send_data_values: &[u16],
) {
    let mut session = build_prepared_multiplayer_start_validation_session(session_id, send_data_values);

    assert!(!session.advance_serial_transfer_cycles(0, 1).unwrap());

    let step_outcome = session.step(0).unwrap();

    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
        active_multiplayer_cycle_count(session.machine(0).unwrap()) - 1
    );
    for machine_index in 1..send_data_values.len() {
        assert_eq!(
            active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
            active_multiplayer_cycle_count(session.machine(machine_index).unwrap()) - 1
        );
    }
}
