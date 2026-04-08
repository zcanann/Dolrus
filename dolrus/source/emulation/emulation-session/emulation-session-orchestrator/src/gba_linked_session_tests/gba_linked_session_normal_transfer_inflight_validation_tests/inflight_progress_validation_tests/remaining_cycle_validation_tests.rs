use super::super::super::gba_linked_session_normal_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_diverged_normal_8_remaining_cycle_counts_after_propagation() {
    run_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(501), 2, 1, build_two_machine_normal_8_inflight_validation_session);
}

#[test]
fn step_rejects_primary_diverged_normal_8_remaining_cycle_counts_after_propagation() {
    run_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(546), 2, 0, build_two_machine_normal_8_inflight_validation_session);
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
fn step_rejects_third_machine_diverged_normal_8_remaining_cycle_counts_after_propagation_in_four_machine_sessions() {
    run_normal_8_remaining_cycle_divergence_after_propagation_test(SessionId(512), 4, 2, build_four_machine_normal_8_inflight_session);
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
fn step_rejects_primary_diverged_normal_32_remaining_cycle_counts_after_propagation() {
    run_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(547), 2, 0, build_two_machine_normal_32_inflight_validation_session);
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
fn step_rejects_third_machine_diverged_normal_32_remaining_cycle_counts_after_propagation_in_four_machine_sessions() {
    run_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(513), 4, 2, build_four_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_32_remaining_cycle_counts_after_propagation() {
    run_normal_32_remaining_cycle_divergence_after_propagation_test(SessionId(510), 4, 3, build_four_machine_normal_32_inflight_session);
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
