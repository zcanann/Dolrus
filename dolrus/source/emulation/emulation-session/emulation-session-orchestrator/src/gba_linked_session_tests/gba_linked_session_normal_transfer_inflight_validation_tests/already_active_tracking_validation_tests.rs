use super::super::gba_linked_session_test_support::*;
use super::shared::*;

#[test]
fn step_rejects_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    run_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(496),
        2,
        1,
        build_two_machine_active_normal_32_start_tracking_validation_session,
    );
}

#[test]
fn step_rejects_primary_machine_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    run_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(556),
        2,
        0,
        build_two_machine_active_normal_32_start_tracking_validation_session,
    );
}

#[test]
fn step_rejects_second_machine_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking_in_three_machine_sessions() {
    run_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(497),
        3,
        1,
        build_three_machine_active_normal_32_start_session,
    );
}

#[test]
fn step_rejects_primary_machine_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking_in_three_machine_sessions() {
    run_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(557),
        3,
        0,
        build_three_machine_active_normal_32_start_session,
    );
}

#[test]
fn step_rejects_second_machine_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking_in_four_machine_sessions() {
    run_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(498),
        4,
        1,
        build_four_machine_active_normal_32_start_session,
    );
}

#[test]
fn step_rejects_primary_machine_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking_in_four_machine_sessions() {
    run_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(558),
        4,
        0,
        build_four_machine_active_normal_32_start_session,
    );
}

#[test]
fn step_rejects_third_machine_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    run_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(499),
        3,
        2,
        build_three_machine_active_normal_32_start_session,
    );
}

#[test]
fn step_rejects_third_machine_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking_in_four_machine_sessions() {
    run_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(511),
        4,
        2,
        build_four_machine_active_normal_32_start_session,
    );
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    run_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(500),
        4,
        3,
        build_four_machine_active_normal_32_start_session,
    );
}

fn run_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
    session_id: SessionId,
    attached_machine_count: usize,
    diverged_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);

    assert!(
        !session
            .advance_serial_transfer_cycles(diverged_machine_index, 1)
            .unwrap()
    );

    let step_error = session.step(0).unwrap_err();
    let (expected_mismatched_machine_index, expected_error_remaining_cycle_count, actual_error_remaining_cycle_count) = if diverged_machine_index == 0 {
        (1, expected_remaining_cycle_count - 1, expected_remaining_cycle_count)
    } else {
        (diverged_machine_index, expected_remaining_cycle_count, expected_remaining_cycle_count - 1)
    };

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine {expected_mismatched_machine_index} to expose Normal32 remaining cycle count {expected_error_remaining_cycle_count}, but found {actual_error_remaining_cycle_count}"
        )
    );

    for machine_index in 0..attached_machine_count {
        let expected_machine_remaining_cycle_count = if machine_index == diverged_machine_index {
            expected_remaining_cycle_count - 1
        } else {
            expected_remaining_cycle_count
        };

        assert_eq!(
            active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32,),
            expected_machine_remaining_cycle_count
        );
    }
}
