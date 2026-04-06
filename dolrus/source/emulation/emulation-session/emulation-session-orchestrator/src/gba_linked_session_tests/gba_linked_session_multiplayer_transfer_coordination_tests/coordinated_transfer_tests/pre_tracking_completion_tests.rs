use super::super::super::gba_linked_session_test_support::*;

#[test]
fn step_completes_multiplayer_transfers_that_are_already_active_before_tracking() {
    let session_id = SessionId(129);
    let mut session = build_three_machine_active_multiplayer_start_session(session_id);

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let step_outcome = session.step(total_cycle_count).unwrap();

    assert_completed_multiplayer_transfer_before_tracking(&session, &step_outcome, &[[0x1111, 0x2222, 0x3333, 0xFFFF]; 3]);
}

#[test]
fn step_completes_multiplayer_transfers_that_are_already_ready_before_tracking() {
    let session_id = SessionId(132);
    let mut session = build_three_machine_ready_multiplayer_completion_session(session_id);

    let step_outcome = session.step(0).unwrap();

    assert_completed_multiplayer_transfer_before_tracking(&session, &step_outcome, &[[0x1111, 0x2222, 0x3333, 0xFFFF]; 3]);
}

#[test]
fn step_completes_four_machine_multiplayer_transfers_that_are_already_active_before_tracking() {
    let session_id = SessionId(333);
    let mut session = build_four_machine_active_multiplayer_start_session(session_id);

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let step_outcome = session.step(total_cycle_count).unwrap();

    assert_completed_multiplayer_transfer_before_tracking(&session, &step_outcome, &[[0x1111, 0x2222, 0x3333, 0x4444]; 4]);
}

#[test]
fn step_completes_four_machine_multiplayer_transfers_that_are_already_ready_before_tracking() {
    let mut session = build_four_machine_ready_multiplayer_completion_session(SessionId(334));

    let step_outcome = session.step(0).unwrap();

    assert_completed_multiplayer_transfer_before_tracking(&session, &step_outcome, &[[0x1111, 0x2222, 0x3333, 0x4444]; 4]);
}

fn assert_completed_multiplayer_transfer_before_tracking(
    session: &GbaLinkedSession,
    step_outcome: &GbaLinkedSessionStepOutcome,
    expected_receive_data: &[[u16; 4]],
) {
    assert_eq!(step_outcome.machine_step_outcomes().len(), expected_receive_data.len());
    assert!(
        !step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );

    for (machine_index, expected_machine_receive_data) in expected_receive_data.iter().enumerate() {
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .multiplayer_receive_data(),
            *expected_machine_receive_data
        );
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
