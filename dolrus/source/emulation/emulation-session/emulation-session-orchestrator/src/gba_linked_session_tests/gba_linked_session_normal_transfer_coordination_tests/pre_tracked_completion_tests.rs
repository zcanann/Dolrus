use super::super::gba_linked_session_test_support::*;

#[test]
fn step_completes_normal_8_transfers_that_are_already_active_before_tracking() {
    let session = run_pre_tracked_normal_transfer_completion_test(
        build_three_machine_active_normal_8_start_session(SessionId(137)),
        GbaSerialMode::Normal8,
        PreTrackedCompletionState::AlreadyActiveBeforeTracking,
        3,
    );

    assert_normal_8_received_data(&session, &[0xFF, 0x11, 0x22]);
}

#[test]
fn step_completes_four_machine_normal_8_transfers_that_are_already_active_before_tracking() {
    let session = run_pre_tracked_normal_transfer_completion_test(
        build_four_machine_active_normal_8_start_session(SessionId(151)),
        GbaSerialMode::Normal8,
        PreTrackedCompletionState::AlreadyActiveBeforeTracking,
        4,
    );

    assert_normal_8_received_data(&session, &[0xFF, 0x11, 0x22, 0x33]);
}

#[test]
fn step_completes_normal_8_transfers_that_are_already_ready_before_tracking() {
    let session = run_pre_tracked_normal_transfer_completion_test(
        build_three_machine_active_normal_8_start_session(SessionId(138)),
        GbaSerialMode::Normal8,
        PreTrackedCompletionState::AlreadyReadyBeforeTracking,
        3,
    );

    assert_normal_8_received_data(&session, &[0xFF, 0x11, 0x22]);
}

#[test]
fn step_completes_four_machine_normal_8_transfers_that_are_already_ready_before_tracking() {
    let session = run_pre_tracked_normal_transfer_completion_test(
        build_four_machine_active_normal_8_start_session(SessionId(152)),
        GbaSerialMode::Normal8,
        PreTrackedCompletionState::AlreadyReadyBeforeTracking,
        4,
    );

    assert_normal_8_received_data(&session, &[0xFF, 0x11, 0x22, 0x33]);
}

#[test]
fn step_completes_normal_32_transfers_that_are_already_active_before_tracking() {
    let session = run_pre_tracked_normal_transfer_completion_test(
        build_three_machine_active_normal_32_start_session(SessionId(139)),
        GbaSerialMode::Normal32,
        PreTrackedCompletionState::AlreadyActiveBeforeTracking,
        3,
    );

    assert_normal_32_received_data(&session, &[0xFFFF_FFFF, 0x1122_3344, 0x5566_7788]);
}

#[test]
fn step_completes_four_machine_normal_32_transfers_that_are_already_active_before_tracking() {
    let session = run_pre_tracked_normal_transfer_completion_test(
        build_four_machine_active_normal_32_start_session(SessionId(153)),
        GbaSerialMode::Normal32,
        PreTrackedCompletionState::AlreadyActiveBeforeTracking,
        4,
    );

    assert_normal_32_received_data(&session, &[0xFFFF_FFFF, 0x1122_3344, 0x5566_7788, 0x99AA_BBCC]);
}

#[test]
fn step_completes_normal_32_transfers_that_are_already_ready_before_tracking() {
    let session = run_pre_tracked_normal_transfer_completion_test(
        build_three_machine_active_normal_32_start_session(SessionId(140)),
        GbaSerialMode::Normal32,
        PreTrackedCompletionState::AlreadyReadyBeforeTracking,
        3,
    );

    assert_normal_32_received_data(&session, &[0xFFFF_FFFF, 0x1122_3344, 0x5566_7788]);
}

#[test]
fn step_completes_four_machine_normal_32_transfers_that_are_already_ready_before_tracking() {
    let session = run_pre_tracked_normal_transfer_completion_test(
        build_four_machine_active_normal_32_start_session(SessionId(154)),
        GbaSerialMode::Normal32,
        PreTrackedCompletionState::AlreadyReadyBeforeTracking,
        4,
    );

    assert_normal_32_received_data(&session, &[0xFFFF_FFFF, 0x1122_3344, 0x5566_7788, 0x99AA_BBCC]);
}

enum PreTrackedCompletionState {
    AlreadyActiveBeforeTracking,
    AlreadyReadyBeforeTracking,
}

fn run_pre_tracked_normal_transfer_completion_test(
    mut session: GbaLinkedSession,
    transfer_mode: GbaSerialMode,
    completion_state: PreTrackedCompletionState,
    machine_count: usize,
) -> GbaLinkedSession {
    let total_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), transfer_mode);
    match completion_state {
        PreTrackedCompletionState::AlreadyActiveBeforeTracking => {}
        PreTrackedCompletionState::AlreadyReadyBeforeTracking => {
            for machine_index in 0..machine_count {
                assert!(
                    session
                        .advance_serial_transfer_cycles(machine_index, total_cycle_count)
                        .unwrap()
                );
            }
        }
    }

    let step_cycle_count = match completion_state {
        PreTrackedCompletionState::AlreadyActiveBeforeTracking => total_cycle_count,
        PreTrackedCompletionState::AlreadyReadyBeforeTracking => 0,
    };
    let step_outcome = session.step(step_cycle_count).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), machine_count);
    assert!(
        !step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_mode(),
        Some(transfer_mode)
    );
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );

    session
}

fn assert_normal_8_received_data(
    session: &GbaLinkedSession,
    expected_received_data: &[u8],
) {
    for (machine_index, expected_data) in expected_received_data.iter().enumerate() {
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .normal_8_data(),
            *expected_data
        );
    }

    assert_all_normal_transfers_cleared(session, expected_received_data.len());
}

fn assert_normal_32_received_data(
    session: &GbaLinkedSession,
    expected_received_data: &[u32],
) {
    for (machine_index, expected_data) in expected_received_data.iter().enumerate() {
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .normal_32_data(),
            *expected_data
        );
    }

    assert_all_normal_transfers_cleared(session, expected_received_data.len());
}

fn assert_all_normal_transfers_cleared(
    session: &GbaLinkedSession,
    machine_count: usize,
) {
    for machine_index in 0..machine_count {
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
