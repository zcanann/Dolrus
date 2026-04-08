use super::super::gba_linked_session_test_support::*;

fn run_diverged_normal_remaining_cycle_count_validation_test(
    mut session: GbaLinkedSession,
    diverged_machine_index: usize,
    expected_machine_count: usize,
) {
    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);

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
            "gba linked session expected machine {expected_mismatched_machine_index} to expose Normal8 remaining cycle count {expected_error_remaining_cycle_count}, but found {actual_error_remaining_cycle_count}"
        )
    );
    for machine_index in 0..expected_machine_count {
        let expected_machine_remaining_cycle_count = if machine_index == diverged_machine_index {
            expected_remaining_cycle_count - 1
        } else {
            expected_remaining_cycle_count
        };

        assert_eq!(
            active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
            expected_machine_remaining_cycle_count
        );
    }
}

fn run_diverged_normal_transfer_cycle_count_validation_test(
    mut session: GbaLinkedSession,
    diverged_machine_index: usize,
    expected_machine_count: usize,
) {
    let primary_transfer_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);

    for machine_index in 1..expected_machine_count {
        let transfer_cycle_count = if machine_index == diverged_machine_index {
            2_048
        } else {
            primary_transfer_cycle_count
        };

        session
            .activate_secondary_normal_transfer(machine_index, transfer_cycle_count)
            .unwrap();
    }

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine {diverged_machine_index} to expose Normal32 transfer cycle count {primary_transfer_cycle_count}, but found 2048"
        )
    );
    for machine_index in 0..expected_machine_count {
        let expected_machine_transfer_cycle_count = if machine_index == diverged_machine_index {
            2_048
        } else {
            primary_transfer_cycle_count
        };

        assert_eq!(
            active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
            expected_machine_transfer_cycle_count
        );
    }
}

#[test]
fn step_rejects_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(142);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    session.activate_secondary_normal_transfer(1, 64).unwrap();

    run_diverged_normal_remaining_cycle_count_validation_test(session, 1, 2);
}

#[test]
fn step_rejects_primary_machine_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(559);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    session.activate_secondary_normal_transfer(1, 64).unwrap();

    run_diverged_normal_remaining_cycle_count_validation_test(session, 0, 2);
}

#[test]
fn step_rejects_second_machine_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_diverged_normal_remaining_cycle_count_validation_test(build_three_machine_active_normal_8_start_session(SessionId(201)), 1, 3);
}

#[test]
fn step_rejects_primary_machine_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_diverged_normal_remaining_cycle_count_validation_test(build_three_machine_active_normal_8_start_session(SessionId(560)), 0, 3);
}

#[test]
fn step_rejects_second_machine_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_diverged_normal_remaining_cycle_count_validation_test(build_four_machine_active_normal_8_start_session(SessionId(202)), 1, 4);
}

#[test]
fn step_rejects_primary_machine_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_diverged_normal_remaining_cycle_count_validation_test(build_four_machine_active_normal_8_start_session(SessionId(561)), 0, 4);
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    run_diverged_normal_remaining_cycle_count_validation_test(build_four_machine_active_normal_8_start_session(SessionId(183)), 3, 4);
}

#[test]
fn step_rejects_third_machine_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    run_diverged_normal_remaining_cycle_count_validation_test(build_three_machine_active_normal_8_start_session(SessionId(199)), 2, 3);
}

#[test]
fn step_rejects_diverged_normal_transfer_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(143);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    run_diverged_normal_transfer_cycle_count_validation_test(session, 1, 2);
}

#[test]
fn step_rejects_second_machine_diverged_normal_transfer_cycle_counts_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_diverged_normal_transfer_cycle_count_validation_test(build_three_machine_prepared_normal_32_start_session(SessionId(203)), 1, 3);
}

#[test]
fn step_rejects_second_machine_diverged_normal_transfer_cycle_counts_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_diverged_normal_transfer_cycle_count_validation_test(build_four_machine_prepared_normal_32_start_session(SessionId(204)), 1, 4);
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_transfer_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    run_diverged_normal_transfer_cycle_count_validation_test(build_four_machine_prepared_normal_32_start_session(SessionId(184)), 3, 4);
}

#[test]
fn step_rejects_third_machine_diverged_normal_transfer_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    run_diverged_normal_transfer_cycle_count_validation_test(build_three_machine_prepared_normal_32_start_session(SessionId(200)), 2, 3);
}
