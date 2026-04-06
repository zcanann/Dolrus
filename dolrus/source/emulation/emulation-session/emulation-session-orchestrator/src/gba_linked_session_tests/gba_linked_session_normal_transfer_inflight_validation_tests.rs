use super::gba_linked_session_test_support::*;

fn build_two_machine_normal_8_inflight_validation_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    session.step(1).unwrap();

    session
}

fn build_two_machine_normal_32_inflight_validation_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    session.step(1).unwrap();

    session
}

fn run_second_machine_mutated_normal_8_send_data_after_zero_cycle_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    let expected_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x22,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x99,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session.write_serial_normal_8_data(1, 0x99).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal8 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x99
    );

    for machine_index in 2..attached_machine_count {
        assert_eq!(
            active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
            expected_cycle_count
        );
    }
}

fn run_second_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let initial_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let expected_configured_transfer_cycle_count = initial_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_1_state.active_transfer_generation().unwrap();
    let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8);

    session.write_serial_control(1, 0x4082).unwrap();

    let reconfigured_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(expected_configured_transfer_cycle_count, 512);
    assert_eq!(reconfigured_machine_1_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_active_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal8 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_active_transfer_cycle_count
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );

    for machine_index in 2..attached_machine_count {
        assert_eq!(
            active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
            expected_active_transfer_cycle_count
        );
    }
}

fn run_second_machine_mutated_normal_32_send_data_after_zero_cycle_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
    let expected_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0x5566_7788,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0x99AA_BBCC,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session.write_serial_normal_32_data(1, 0x99AA_BBCC).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal32 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x99AA_BBCC
    );

    for machine_index in 2..attached_machine_count {
        assert_eq!(
            active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
            expected_cycle_count
        );
    }
}

fn run_second_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let initial_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let expected_configured_transfer_cycle_count = initial_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_1_state.active_transfer_generation().unwrap();
    let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32);

    session.write_serial_control(1, 0x5082).unwrap();

    let reconfigured_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(expected_configured_transfer_cycle_count, 2_048);
    assert_eq!(reconfigured_machine_1_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32),
        expected_active_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal32 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32),
        expected_active_transfer_cycle_count
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );

    for machine_index in 2..attached_machine_count {
        assert_eq!(
            active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
            expected_active_transfer_cycle_count
        );
    }
}

fn run_secondary_normal_8_remaining_cycle_divergence_after_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    diverged_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let expected_total_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    let expected_request = GbaSerialTransferRequest::Normal8 {
        send_data: session
            .machine(diverged_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        remaining_cycle_count: expected_remaining_cycle_count,
        total_cycle_count: expected_total_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal8 {
        send_data: session
            .machine(diverged_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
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
            "gba linked session observed machine {diverged_machine_index} mutate its in-flight Normal8 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );

    for machine_index in 0..attached_machine_count {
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

fn run_secondary_normal_32_remaining_cycle_divergence_after_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    diverged_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let expected_total_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
    let expected_request = GbaSerialTransferRequest::Normal32 {
        send_data: session
            .machine(diverged_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        remaining_cycle_count: expected_remaining_cycle_count,
        total_cycle_count: expected_total_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal32 {
        send_data: session
            .machine(diverged_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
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
            "gba linked session observed machine {diverged_machine_index} mutate its in-flight Normal32 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );

    for machine_index in 0..attached_machine_count {
        let expected_machine_remaining_cycle_count = if machine_index == diverged_machine_index {
            expected_remaining_cycle_count - 1
        } else {
            expected_remaining_cycle_count
        };

        assert_eq!(
            active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
            expected_machine_remaining_cycle_count
        );
    }
}

fn run_second_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session.write_serial_control(1, 0x4000).unwrap();
    session.write_serial_control(1, 0x4082).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 locally restart its in-flight Normal8 transfer before the session owner completed it"
    );

    for machine_index in 0..attached_machine_count {
        assert_eq!(
            active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
            64
        );
    }
}

fn run_second_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session.write_serial_control(1, 0x5000).unwrap();
    session.write_serial_control(1, 0x5082).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 locally restart its in-flight Normal32 transfer before the session owner completed it"
    );

    for machine_index in 0..attached_machine_count {
        assert_eq!(
            active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
            256
        );
    }
}

fn run_second_machine_mode_switch_while_a_linked_normal_transfer_is_in_progress_test(
    session_id: SessionId,
    attached_machine_count: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session.write_serial_mode_control(1, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 switch serial mode from Normal32 to JoyBus while a linked Normal32 transfer was in progress"
    );
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);

    assert_eq!(active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);

    for machine_index in 2..attached_machine_count {
        assert_eq!(active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32), 256);
    }
}

fn run_second_machine_cleared_linked_normal_transfer_before_owner_completion_test(
    session_id: SessionId,
    attached_machine_count: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session.write_serial_control(1, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed only {} of {} attached machines still reporting an in-flight Normal8 transfer before the session owner completed it",
            attached_machine_count - 1,
            attached_machine_count
        )
    );
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert!(
        session
            .machine(0)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );

    for machine_index in 2..attached_machine_count {
        assert!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .is_some()
        );
    }
}

fn run_secondary_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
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

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine {diverged_machine_index} to expose Normal32 remaining cycle count {expected_remaining_cycle_count}, but found {}",
            expected_remaining_cycle_count - 1
        )
    );

    for machine_index in 0..attached_machine_count {
        let expected_machine_remaining_cycle_count = if machine_index == diverged_machine_index {
            expected_remaining_cycle_count - 1
        } else {
            expected_remaining_cycle_count
        };

        assert_eq!(
            active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
            expected_machine_remaining_cycle_count
        );
    }
}

#[test]
fn step_rejects_diverged_normal_8_remaining_cycle_counts_after_propagation() {
    run_secondary_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(501), 2, 1, build_two_machine_normal_8_inflight_validation_session);
}

#[test]
fn step_rejects_second_machine_diverged_normal_8_remaining_cycle_counts_after_propagation_in_three_machine_sessions() {
    run_secondary_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(502), 3, 1, build_three_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_second_machine_diverged_normal_8_remaining_cycle_counts_after_propagation_in_four_machine_sessions() {
    run_secondary_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(503), 4, 1, build_four_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_third_machine_diverged_normal_8_remaining_cycle_counts_after_propagation() {
    run_secondary_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(504), 3, 2, build_three_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_8_remaining_cycle_counts_after_propagation() {
    run_secondary_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(505), 4, 3, build_four_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_diverged_normal_32_remaining_cycle_counts_after_propagation() {
    run_secondary_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(506), 2, 1, build_two_machine_normal_32_inflight_validation_session);
}

#[test]
fn step_rejects_second_machine_diverged_normal_32_remaining_cycle_counts_after_propagation_in_three_machine_sessions() {
    run_secondary_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(507), 3, 1, build_three_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_second_machine_diverged_normal_32_remaining_cycle_counts_after_propagation_in_four_machine_sessions() {
    run_secondary_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(508), 4, 1, build_four_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_third_machine_diverged_normal_32_remaining_cycle_counts_after_propagation() {
    run_secondary_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(509), 3, 2, build_three_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_32_remaining_cycle_counts_after_propagation() {
    run_secondary_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(510), 4, 3, build_four_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    let session_id = SessionId(496);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    session.activate_secondary_normal_transfer(1, 256).unwrap();

    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);

    assert!(!session.advance_serial_transfer_cycles(1, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine 1 to expose Normal32 remaining cycle count {expected_remaining_cycle_count}, but found {}",
            expected_remaining_cycle_count - 1
        )
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32),
        expected_remaining_cycle_count - 1
    );
}

#[test]
fn step_rejects_second_machine_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking_in_three_machine_sessions() {
    run_secondary_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(497),
        3,
        1,
        build_three_machine_active_normal_32_start_session,
    );
}

#[test]
fn step_rejects_second_machine_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking_in_four_machine_sessions() {
    run_secondary_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(498),
        4,
        1,
        build_four_machine_active_normal_32_start_session,
    );
}

#[test]
fn step_rejects_third_machine_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    run_secondary_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(499),
        3,
        2,
        build_three_machine_active_normal_32_start_session,
    );
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_32_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    run_secondary_normal_32_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(500),
        4,
        3,
        build_four_machine_active_normal_32_start_session,
    );
}

#[test]
fn step_rejects_mutated_normal_8_send_data_after_zero_cycle_propagation() {
    let session_id = SessionId(117);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    let expected_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x22,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x99,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session.write_serial_normal_8_data(1, 0x99).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal8 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x99
    );
}

#[test]
fn step_rejects_primary_mutated_normal_8_send_data_after_zero_cycle_propagation() {
    let session_id = SessionId(119);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    let expected_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x11,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x44,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session.write_serial_normal_8_data(0, 0x44).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 0 mutate its in-flight Normal8 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x44
    );
}

#[test]
fn step_rejects_second_machine_mutated_normal_8_send_data_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_second_machine_mutated_normal_8_send_data_after_zero_cycle_propagation_test(
        SessionId(477),
        3,
        build_three_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_second_machine_mutated_normal_8_send_data_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_second_machine_mutated_normal_8_send_data_after_zero_cycle_propagation_test(
        SessionId(478),
        4,
        build_four_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_mutated_normal_8_send_data_after_zero_cycle_propagation() {
    let mut session = build_three_machine_normal_8_session_after_zero_cycle_propagation(SessionId(190));

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    let expected_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x33,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x44,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session.write_serial_normal_8_data(2, 0x44).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 2 mutate its in-flight Normal8 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal8),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x44
    );
}

#[test]
fn step_rejects_fourth_machine_mutated_normal_8_send_data_after_zero_cycle_propagation() {
    let mut session = build_four_machine_normal_8_session_after_zero_cycle_propagation(SessionId(191));

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    let expected_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x44,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x55,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session.write_serial_normal_8_data(3, 0x55).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 3 mutate its in-flight Normal8 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal8),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x55
    );
}

#[test]
fn step_rejects_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation() {
    let session_id = SessionId(115);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    let initial_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let expected_configured_transfer_cycle_count = initial_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_1_state.active_transfer_generation().unwrap();
    let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8);

    session.write_serial_control(1, 0x4082).unwrap();

    let reconfigured_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(expected_configured_transfer_cycle_count, 512);
    assert_eq!(reconfigured_machine_1_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_active_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal8 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_active_transfer_cycle_count
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );
}

#[test]
fn step_rejects_second_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_second_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation_test(
        SessionId(479),
        3,
        build_three_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_second_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_second_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation_test(
        SessionId(480),
        4,
        build_four_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation() {
    let mut session = build_three_machine_normal_8_session_after_zero_cycle_propagation(SessionId(192));

    let initial_machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();
    let expected_configured_transfer_cycle_count = initial_machine_2_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_2_state.active_transfer_generation().unwrap();
    let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal8);

    session.write_serial_control(2, 0x4082).unwrap();

    let reconfigured_machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_2_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(expected_configured_transfer_cycle_count, 512);
    assert_eq!(reconfigured_machine_2_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_normal_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal8),
        expected_active_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 2 mutate its in-flight Normal8 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal8),
        expected_active_transfer_cycle_count
    );
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );
}

#[test]
fn step_rejects_fourth_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation() {
    let mut session = build_four_machine_normal_8_session_after_zero_cycle_propagation(SessionId(193));

    let initial_machine_3_state = session.machine(3).unwrap().serial_port_state().unwrap();
    let expected_configured_transfer_cycle_count = initial_machine_3_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_3_state.active_transfer_generation().unwrap();
    let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal8);

    session.write_serial_control(3, 0x4082).unwrap();

    let reconfigured_machine_3_state = session.machine(3).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_3_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(expected_configured_transfer_cycle_count, 512);
    assert_eq!(reconfigured_machine_3_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_normal_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal8),
        expected_active_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 3 mutate its in-flight Normal8 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal8),
        expected_active_transfer_cycle_count
    );
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );
}

#[test]
fn step_rejects_mutated_normal_32_send_data_after_zero_cycle_propagation() {
    let session_id = SessionId(118);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
    let expected_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0x5566_7788,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0x99AA_BBCC,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session.write_serial_normal_32_data(1, 0x99AA_BBCC).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal32 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x99AA_BBCC
    );
}

#[test]
fn step_rejects_second_machine_mutated_normal_32_send_data_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_second_machine_mutated_normal_32_send_data_after_zero_cycle_propagation_test(
        SessionId(481),
        3,
        build_three_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_second_machine_mutated_normal_32_send_data_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_second_machine_mutated_normal_32_send_data_after_zero_cycle_propagation_test(
        SessionId(482),
        4,
        build_four_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_mutated_normal_32_send_data_after_zero_cycle_propagation() {
    let mut session = build_three_machine_normal_32_session_after_zero_cycle_propagation(SessionId(196));

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
    let expected_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0x99AA_BBCC,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0x1234_5678,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session.write_serial_normal_32_data(2, 0x1234_5678).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 2 mutate its in-flight Normal32 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal32),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x1234_5678
    );
}

#[test]
fn step_rejects_fourth_machine_mutated_normal_32_send_data_after_zero_cycle_propagation() {
    let mut session = build_four_machine_normal_32_session_after_zero_cycle_propagation(SessionId(146));

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
    let expected_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0xDDEE_FF00,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0x1234_5678,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session.write_serial_normal_32_data(3, 0x1234_5678).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 3 mutate its in-flight Normal32 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal32),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x1234_5678
    );
}

#[test]
fn step_rejects_primary_mutated_normal_32_send_data_after_zero_cycle_propagation() {
    let session_id = SessionId(120);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
    let expected_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0x1122_3344,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0xAABB_CCDD,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session.write_serial_normal_32_data(0, 0xAABB_CCDD).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 0 mutate its in-flight Normal32 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0xAABB_CCDD
    );
}

#[test]
fn step_rejects_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation() {
    let session_id = SessionId(116);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    let initial_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let expected_configured_transfer_cycle_count = initial_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_1_state.active_transfer_generation().unwrap();
    let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32);

    session.write_serial_control(1, 0x5082).unwrap();

    let reconfigured_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(expected_configured_transfer_cycle_count, 2_048);
    assert_eq!(reconfigured_machine_1_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32),
        expected_active_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal32 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32),
        expected_active_transfer_cycle_count
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );
}

#[test]
fn step_rejects_second_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_second_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation_test(
        SessionId(483),
        3,
        build_three_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_second_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_second_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation_test(
        SessionId(484),
        4,
        build_four_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation() {
    let mut session = build_three_machine_normal_32_session_after_zero_cycle_propagation(SessionId(197));

    let initial_machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();
    let expected_configured_transfer_cycle_count = initial_machine_2_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_2_state.active_transfer_generation().unwrap();
    let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal32);

    session.write_serial_control(2, 0x5082).unwrap();

    let reconfigured_machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_2_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(expected_configured_transfer_cycle_count, 2_048);
    assert_eq!(reconfigured_machine_2_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_normal_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal32),
        expected_active_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 2 mutate its in-flight Normal32 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal32),
        expected_active_transfer_cycle_count
    );
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );
}

#[test]
fn step_rejects_fourth_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation() {
    let mut session = build_four_machine_normal_32_session_after_zero_cycle_propagation(SessionId(147));

    let initial_machine_3_state = session.machine(3).unwrap().serial_port_state().unwrap();
    let expected_configured_transfer_cycle_count = initial_machine_3_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_3_state.active_transfer_generation().unwrap();
    let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal32);

    session.write_serial_control(3, 0x5082).unwrap();

    let reconfigured_machine_3_state = session.machine(3).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_3_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(expected_configured_transfer_cycle_count, 2_048);
    assert_eq!(reconfigured_machine_3_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_normal_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal32),
        expected_active_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 3 mutate its in-flight Normal32 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal32),
        expected_active_transfer_cycle_count
    );
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );
}

#[test]
fn step_rejects_locally_restarted_normal_transfer_that_diverges_cycle_counts_after_propagation() {
    let session_id = SessionId(108);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

    let propagation_step_outcome = session.step(1).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );

    session.write_serial_control(1, 0x5000).unwrap();
    session.write_serial_control(1, 0x5080).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 locally restart its in-flight Normal32 transfer before the session owner completed it"
    );
    assert_eq!(active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32), 2048);
}

#[test]
fn step_rejects_locally_restarted_normal_8_transfer_after_zero_cycle_propagation() {
    let session_id = SessionId(109);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    session.write_serial_control(1, 0x4000).unwrap();
    session.write_serial_control(1, 0x4082).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 locally restart its in-flight Normal8 transfer before the session owner completed it"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8), 64);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8), 64);
}

#[test]
fn step_rejects_second_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_second_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation_test(
        SessionId(485),
        3,
        build_three_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_second_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_second_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation_test(
        SessionId(486),
        4,
        build_four_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation() {
    let mut session = build_three_machine_normal_8_session_after_zero_cycle_propagation(SessionId(194));

    session.write_serial_control(2, 0x4000).unwrap();
    session.write_serial_control(2, 0x4082).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 2 locally restart its in-flight Normal8 transfer before the session owner completed it"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8), 64);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8), 64);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal8), 64);
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation() {
    let mut session = build_four_machine_normal_8_session_after_zero_cycle_propagation(SessionId(195));

    session.write_serial_control(3, 0x4000).unwrap();
    session.write_serial_control(3, 0x4082).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 3 locally restart its in-flight Normal8 transfer before the session owner completed it"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8), 64);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8), 64);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal8), 64);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal8), 64);
}

#[test]
fn step_rejects_locally_restarted_normal_32_transfer_after_zero_cycle_propagation() {
    let session_id = SessionId(110);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    session.write_serial_control(1, 0x5000).unwrap();
    session.write_serial_control(1, 0x5082).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 locally restart its in-flight Normal32 transfer before the session owner completed it"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32), 256);
}

#[test]
fn step_rejects_second_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_second_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation_test(
        SessionId(487),
        3,
        build_three_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_second_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_second_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation_test(
        SessionId(488),
        4,
        build_four_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation() {
    let mut session = build_three_machine_normal_32_session_after_zero_cycle_propagation(SessionId(198));

    session.write_serial_control(2, 0x5000).unwrap();
    session.write_serial_control(2, 0x5082).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 2 locally restart its in-flight Normal32 transfer before the session owner completed it"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal32), 256);
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation() {
    let mut session = build_four_machine_normal_32_session_after_zero_cycle_propagation(SessionId(148));

    session.write_serial_control(3, 0x5000).unwrap();
    session.write_serial_control(3, 0x5082).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 3 locally restart its in-flight Normal32 transfer before the session owner completed it"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal32), 256);
}

#[test]
fn step_rejects_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    let session_id = SessionId(124);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    session.step(1).unwrap();

    session.write_serial_mode_control(1, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 switch serial mode from Normal32 to JoyBus while a linked Normal32 transfer was in progress"
    );
}

#[test]
fn step_rejects_second_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress_in_three_machine_sessions() {
    run_second_machine_mode_switch_while_a_linked_normal_transfer_is_in_progress_test(SessionId(489), 3, build_three_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_second_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress_in_four_machine_sessions() {
    run_second_machine_mode_switch_while_a_linked_normal_transfer_is_in_progress_test(SessionId(490), 4, build_four_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_third_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    let mut session = build_three_machine_normal_32_inflight_session(SessionId(149));

    session.write_serial_mode_control(2, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 2 switch serial mode from Normal32 to JoyBus while a linked Normal32 transfer was in progress"
    );
}

#[test]
fn step_rejects_fourth_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    let mut session = build_four_machine_normal_32_inflight_session(SessionId(156));

    session.write_serial_mode_control(3, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 3 switch serial mode from Normal32 to JoyBus while a linked Normal32 transfer was in progress"
    );
}

#[test]
fn step_rejects_cleared_linked_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(34);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    session.step(1).unwrap();

    session.write_serial_control(1, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 1 of 2 attached machines still reporting an in-flight Normal8 transfer before the session owner completed it"
    );
}

#[test]
fn step_rejects_second_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them_in_three_machine_sessions() {
    run_second_machine_cleared_linked_normal_transfer_before_owner_completion_test(SessionId(491), 3, build_three_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_second_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them_in_four_machine_sessions() {
    run_second_machine_cleared_linked_normal_transfer_before_owner_completion_test(SessionId(492), 4, build_four_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_third_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them() {
    let mut session = build_three_machine_normal_8_inflight_session(SessionId(150));

    session.write_serial_control(2, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 2 of 3 attached machines still reporting an in-flight Normal8 transfer before the session owner completed it"
    );
}

#[test]
fn step_rejects_fourth_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them() {
    let mut session = build_four_machine_normal_8_inflight_session(SessionId(157));

    session.write_serial_control(3, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 3 of 4 attached machines still reporting an in-flight Normal8 transfer before the session owner completed it"
    );
}

#[test]
fn step_rejects_fully_cleared_linked_normal_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(125);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    session.step(1).unwrap();

    session.write_serial_control(0, 0x4002).unwrap();
    session.write_serial_control(1, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Normal8 transfer disappear before the session owner completed it"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fully_cleared_three_machine_linked_normal_transfers_before_the_session_owner_completes_them() {
    let mut session = build_three_machine_normal_8_inflight_session(SessionId(151));

    session.write_serial_control(0, 0x4002).unwrap();
    session.write_serial_control(1, 0x4000).unwrap();
    session.write_serial_control(2, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Normal8 transfer disappear before the session owner completed it"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fully_cleared_four_machine_linked_normal_transfers_before_the_session_owner_completes_them() {
    let mut session = build_four_machine_normal_8_inflight_session(SessionId(158));

    session.write_serial_control(0, 0x4002).unwrap();
    session.write_serial_control(1, 0x4000).unwrap();
    session.write_serial_control(2, 0x4000).unwrap();
    session.write_serial_control(3, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Normal8 transfer disappear before the session owner completed it"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(3).unwrap().active_serial_transfer().unwrap(), None);
}
