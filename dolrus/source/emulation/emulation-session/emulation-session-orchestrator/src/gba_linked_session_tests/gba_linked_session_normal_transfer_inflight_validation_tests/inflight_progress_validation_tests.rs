use super::super::gba_linked_session_test_support::*;
use super::shared::*;

#[test]
fn step_rejects_diverged_normal_8_remaining_cycle_counts_after_propagation() {
    run_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(501), 2, 1, build_two_machine_normal_8_inflight_validation_session);
}

#[test]
fn step_rejects_second_machine_diverged_normal_8_remaining_cycle_counts_after_propagation_in_three_machine_sessions() {
    run_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(502), 3, 1, build_three_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_second_machine_diverged_normal_8_remaining_cycle_counts_after_propagation_in_four_machine_sessions() {
    run_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(503), 4, 1, build_four_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_third_machine_diverged_normal_8_remaining_cycle_counts_after_propagation() {
    run_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(504), 3, 2, build_three_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_8_remaining_cycle_counts_after_propagation() {
    run_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(505), 4, 3, build_four_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_diverged_normal_32_remaining_cycle_counts_after_propagation() {
    run_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(506), 2, 1, build_two_machine_normal_32_inflight_validation_session);
}

#[test]
fn step_rejects_second_machine_diverged_normal_32_remaining_cycle_counts_after_propagation_in_three_machine_sessions() {
    run_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(507), 3, 1, build_three_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_second_machine_diverged_normal_32_remaining_cycle_counts_after_propagation_in_four_machine_sessions() {
    run_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(508), 4, 1, build_four_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_third_machine_diverged_normal_32_remaining_cycle_counts_after_propagation() {
    run_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(509), 3, 2, build_three_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_32_remaining_cycle_counts_after_propagation() {
    run_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(510), 4, 3, build_four_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    run_normal_32_mode_switch_inflight_validation_test(SessionId(124), 2, 1, build_two_machine_normal_32_inflight_validation_session);
}

#[test]
fn step_rejects_second_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress_in_three_machine_sessions() {
    run_normal_32_mode_switch_inflight_validation_test(SessionId(489), 3, 1, build_three_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_second_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress_in_four_machine_sessions() {
    run_normal_32_mode_switch_inflight_validation_test(SessionId(490), 4, 1, build_four_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_third_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    run_normal_32_mode_switch_inflight_validation_test(SessionId(149), 3, 2, build_three_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_fourth_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    run_normal_32_mode_switch_inflight_validation_test(SessionId(156), 4, 3, build_four_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_cleared_linked_transfers_before_the_session_owner_completes_them() {
    run_normal_8_partial_clear_before_completion_validation_test(SessionId(34), 2, 1, build_two_machine_normal_8_inflight_validation_session);
}

#[test]
fn step_rejects_second_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them_in_three_machine_sessions() {
    run_normal_8_partial_clear_before_completion_validation_test(SessionId(491), 3, 1, build_three_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_second_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them_in_four_machine_sessions() {
    run_normal_8_partial_clear_before_completion_validation_test(SessionId(492), 4, 1, build_four_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_third_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them() {
    run_normal_8_partial_clear_before_completion_validation_test(SessionId(150), 3, 2, build_three_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_fourth_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them() {
    run_normal_8_partial_clear_before_completion_validation_test(SessionId(157), 4, 3, build_four_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_fully_cleared_linked_normal_transfers_before_the_session_owner_completes_them() {
    run_fully_cleared_normal_8_transfer_before_owner_completion_validation_test(SessionId(125), 2, build_two_machine_normal_8_inflight_validation_session);
}

#[test]
fn step_rejects_fully_cleared_three_machine_linked_normal_transfers_before_the_session_owner_completes_them() {
    run_fully_cleared_normal_8_transfer_before_owner_completion_validation_test(SessionId(151), 3, build_three_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_fully_cleared_four_machine_linked_normal_transfers_before_the_session_owner_completes_them() {
    run_fully_cleared_normal_8_transfer_before_owner_completion_validation_test(SessionId(158), 4, build_four_machine_normal_8_inflight_session);
}

fn run_normal_8_remaining_cycle_divergence_after_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    diverged_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let expected_total_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    let expected_send_data = session
        .machine(diverged_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .normal_8_data();
    let expected_request = GbaSerialTransferRequest::Normal8 {
        send_data: expected_send_data,
        remaining_cycle_count: expected_remaining_cycle_count,
        total_cycle_count: expected_total_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal8 {
        send_data: expected_send_data,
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
            active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8,),
            expected_machine_remaining_cycle_count
        );
    }
}

fn run_normal_32_remaining_cycle_divergence_after_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    diverged_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let expected_total_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
    let expected_send_data = session
        .machine(diverged_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .normal_32_data();
    let expected_request = GbaSerialTransferRequest::Normal32 {
        send_data: expected_send_data,
        remaining_cycle_count: expected_remaining_cycle_count,
        total_cycle_count: expected_total_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal32 {
        send_data: expected_send_data,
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
            active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32,),
            expected_machine_remaining_cycle_count
        );
    }
}

fn run_normal_32_mode_switch_inflight_validation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    switched_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session
        .write_serial_mode_control(switched_machine_index, 0xC000)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {switched_machine_index} switch serial mode from Normal32 to JoyBus while a linked Normal32 transfer was in progress"
        )
    );
    assert_eq!(
        session
            .machine(switched_machine_index)
            .unwrap()
            .active_serial_transfer()
            .unwrap(),
        None
    );

    for machine_index in 0..attached_machine_count {
        if machine_index == switched_machine_index {
            continue;
        }

        assert_eq!(active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32), 256);
    }
}

fn run_normal_8_partial_clear_before_completion_validation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    cleared_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session
        .write_serial_control(cleared_machine_index, 0x4000)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed only {} of {} attached machines still reporting an in-flight Normal8 transfer before the session owner completed it",
            attached_machine_count - 1,
            attached_machine_count
        )
    );

    for machine_index in 0..attached_machine_count {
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

fn run_fully_cleared_normal_8_transfer_before_owner_completion_validation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session.write_serial_control(0, 0x4002).unwrap();

    for machine_index in 1..attached_machine_count {
        session.write_serial_control(machine_index, 0x4000).unwrap();
    }

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Normal8 transfer disappear before the session owner completed it"
    );

    for machine_index in 0..attached_machine_count {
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
