use super::super::gba_linked_session_test_support::*;

fn run_second_machine_diverged_normal_remaining_cycle_count_validation_test(
    mut session: GbaLinkedSession,
    expected_machine_count: usize,
) {
    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);

    assert!(!session.advance_serial_transfer_cycles(1, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine 1 to expose Normal8 remaining cycle count {expected_remaining_cycle_count}, but found {}",
            expected_remaining_cycle_count - 1
        )
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count - 1
    );

    for machine_index in 2..expected_machine_count {
        assert_eq!(
            active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
            expected_remaining_cycle_count
        );
    }
}

fn run_second_machine_diverged_normal_transfer_cycle_count_validation_test(
    mut session: GbaLinkedSession,
    expected_machine_count: usize,
) {
    let primary_transfer_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);

    session.activate_secondary_normal_transfer(1, 2_048).unwrap();

    for machine_index in 2..expected_machine_count {
        session
            .activate_secondary_normal_transfer(machine_index, primary_transfer_cycle_count)
            .unwrap();
    }

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected machine 1 to expose Normal32 transfer cycle count 256, but found 2048"
    );
    assert_eq!(active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32), 2_048);

    for machine_index in 2..expected_machine_count {
        assert_eq!(
            active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
            primary_transfer_cycle_count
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

    assert!(!session.advance_serial_transfer_cycles(1, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected machine 1 to expose Normal8 remaining cycle count 64, but found 63"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8), 64);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8), 63);
}

#[test]
fn step_rejects_second_machine_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_second_machine_diverged_normal_remaining_cycle_count_validation_test(build_three_machine_active_normal_8_start_session(SessionId(201)), 3);
}

#[test]
fn step_rejects_second_machine_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_second_machine_diverged_normal_remaining_cycle_count_validation_test(build_four_machine_active_normal_8_start_session(SessionId(202)), 4);
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    let mut session = build_four_machine_active_normal_8_start_session(SessionId(183));

    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);

    assert!(!session.advance_serial_transfer_cycles(3, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine 3 to expose Normal8 remaining cycle count {expected_remaining_cycle_count}, but found {}",
            expected_remaining_cycle_count - 1
        )
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count - 1
    );
}

#[test]
fn step_rejects_third_machine_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    let mut session = build_three_machine_active_normal_8_start_session(SessionId(199));

    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);

    assert!(!session.advance_serial_transfer_cycles(2, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine 2 to expose Normal8 remaining cycle count {expected_remaining_cycle_count}, but found {}",
            expected_remaining_cycle_count - 1
        )
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count - 1
    );
}

#[test]
fn step_rejects_diverged_normal_transfer_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(143);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    session.activate_secondary_normal_transfer(1, 2048).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected machine 1 to expose Normal32 transfer cycle count 256, but found 2048"
    );
    assert_eq!(active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32), 2048);
}

#[test]
fn step_rejects_second_machine_diverged_normal_transfer_cycle_counts_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_second_machine_diverged_normal_transfer_cycle_count_validation_test(build_three_machine_prepared_normal_32_start_session(SessionId(203)), 3);
}

#[test]
fn step_rejects_second_machine_diverged_normal_transfer_cycle_counts_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_second_machine_diverged_normal_transfer_cycle_count_validation_test(build_four_machine_prepared_normal_32_start_session(SessionId(204)), 4);
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_transfer_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    let mut session = build_four_machine_prepared_normal_32_start_session(SessionId(184));

    let primary_transfer_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);

    session
        .activate_secondary_normal_transfer(1, primary_transfer_cycle_count)
        .unwrap();
    session
        .activate_secondary_normal_transfer(2, primary_transfer_cycle_count)
        .unwrap();
    session.activate_secondary_normal_transfer(3, 2048).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected machine 3 to expose Normal32 transfer cycle count 256, but found 2048"
    );
    assert_eq!(active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal32), 2048);
}

#[test]
fn step_rejects_third_machine_diverged_normal_transfer_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    let mut session = build_three_machine_prepared_normal_32_start_session(SessionId(200));

    let primary_transfer_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);

    session
        .activate_secondary_normal_transfer(1, primary_transfer_cycle_count)
        .unwrap();
    session.activate_secondary_normal_transfer(2, 2048).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected machine 2 to expose Normal32 transfer cycle count 256, but found 2048"
    );
    assert_eq!(active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal32), 2048);
}

#[test]
fn step_rejects_diverged_normal_remaining_cycle_counts_after_propagation() {
    let session_id = SessionId(107);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

    let propagation_step_outcome = session.step(1).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );

    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    assert_eq!(expected_remaining_cycle_count, 63);
    assert!(!session.advance_serial_transfer_cycles(1, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal8 transfer from Normal8 {{ send_data: 34, remaining_cycle_count: {expected_remaining_cycle_count}, total_cycle_count: 64 }} to Normal8 {{ send_data: 34, remaining_cycle_count: {}, total_cycle_count: 64 }} before the session owner completed it",
            expected_remaining_cycle_count - 1
        )
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count - 1
    );
}
