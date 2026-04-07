use super::super::super::gba_linked_session_normal_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_mutated_normal_8_send_data_after_zero_cycle_propagation() {
    run_normal_8_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(117),
        2,
        1,
        0x99,
        build_two_machine_normal_8_zero_cycle_propagated_validation_session,
    );
}

#[test]
fn step_rejects_primary_mutated_normal_8_send_data_after_zero_cycle_propagation() {
    run_normal_8_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(119),
        2,
        0,
        0x44,
        build_two_machine_normal_8_zero_cycle_propagated_validation_session,
    );
}

#[test]
fn step_rejects_second_machine_mutated_normal_8_send_data_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_normal_8_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(477),
        3,
        1,
        0x99,
        build_three_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_second_machine_mutated_normal_8_send_data_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_normal_8_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(478),
        4,
        1,
        0x99,
        build_four_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_mutated_normal_8_send_data_after_zero_cycle_propagation() {
    run_normal_8_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(190),
        3,
        2,
        0x44,
        build_three_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_mutated_normal_8_send_data_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_normal_8_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(520),
        4,
        2,
        0x44,
        build_four_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_fourth_machine_mutated_normal_8_send_data_after_zero_cycle_propagation() {
    run_normal_8_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(191),
        4,
        3,
        0x55,
        build_four_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_mutated_normal_32_send_data_after_zero_cycle_propagation() {
    run_normal_32_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(118),
        2,
        1,
        0x99AA_BBCC,
        build_two_machine_normal_32_zero_cycle_propagated_validation_session,
    );
}

#[test]
fn step_rejects_second_machine_mutated_normal_32_send_data_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_normal_32_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(481),
        3,
        1,
        0x99AA_BBCC,
        build_three_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_second_machine_mutated_normal_32_send_data_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_normal_32_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(482),
        4,
        1,
        0x99AA_BBCC,
        build_four_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_mutated_normal_32_send_data_after_zero_cycle_propagation() {
    run_normal_32_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(196),
        3,
        2,
        0x1234_5678,
        build_three_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_mutated_normal_32_send_data_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_normal_32_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(521),
        4,
        2,
        0x1234_5678,
        build_four_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_fourth_machine_mutated_normal_32_send_data_after_zero_cycle_propagation() {
    run_normal_32_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(146),
        4,
        3,
        0x1234_5678,
        build_four_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_primary_mutated_normal_32_send_data_after_zero_cycle_propagation() {
    run_normal_32_send_data_mutation_after_zero_cycle_propagation_test(
        SessionId(120),
        2,
        0,
        0xAABB_CCDD,
        build_two_machine_normal_32_zero_cycle_propagated_validation_session,
    );
}

fn run_normal_8_send_data_mutation_after_zero_cycle_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    mutated_machine_index: usize,
    mutated_send_data: u8,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    let expected_send_data = session
        .machine(mutated_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .normal_8_data();
    let expected_request = GbaSerialTransferRequest::Normal8 {
        send_data: expected_send_data,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal8 {
        send_data: mutated_send_data,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session
        .write_serial_normal_8_data(mutated_machine_index, mutated_send_data)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {mutated_machine_index} mutate its in-flight Normal8 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(mutated_machine_index).unwrap(), GbaSerialMode::Normal8,),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        mutated_send_data
    );

    for machine_index in 0..attached_machine_count {
        assert_eq!(
            active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
            expected_cycle_count
        );
    }
}

fn run_normal_32_send_data_mutation_after_zero_cycle_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    mutated_machine_index: usize,
    mutated_send_data: u32,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
    let expected_send_data = session
        .machine(mutated_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .normal_32_data();
    let expected_request = GbaSerialTransferRequest::Normal32 {
        send_data: expected_send_data,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal32 {
        send_data: mutated_send_data,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session
        .write_serial_normal_32_data(mutated_machine_index, mutated_send_data)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {mutated_machine_index} mutate its in-flight Normal32 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(mutated_machine_index).unwrap(), GbaSerialMode::Normal32,),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        mutated_send_data
    );

    for machine_index in 0..attached_machine_count {
        assert_eq!(
            active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
            expected_cycle_count
        );
    }
}
