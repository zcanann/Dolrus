use super::super::super::gba_linked_session_normal_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_normal_8_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(115),
        2,
        1,
        build_two_machine_normal_8_zero_cycle_propagated_validation_session,
    );
}

#[test]
fn step_rejects_primary_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_normal_8_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(550),
        2,
        0,
        build_two_machine_normal_8_zero_cycle_propagated_validation_session,
    );
}

#[test]
fn step_rejects_second_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_normal_8_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(479),
        3,
        1,
        build_three_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_second_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_normal_8_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(480),
        4,
        1,
        build_four_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_normal_8_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(192),
        3,
        2,
        build_three_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_normal_8_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(516),
        4,
        2,
        build_four_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_fourth_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_normal_8_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(193),
        4,
        3,
        build_four_machine_normal_8_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_normal_32_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(116),
        2,
        1,
        build_two_machine_normal_32_zero_cycle_propagated_validation_session,
    );
}

#[test]
fn step_rejects_primary_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_normal_32_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(551),
        2,
        0,
        build_two_machine_normal_32_zero_cycle_propagated_validation_session,
    );
}

#[test]
fn step_rejects_second_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_normal_32_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(483),
        3,
        1,
        build_three_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_second_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_normal_32_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(484),
        4,
        1,
        build_four_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_normal_32_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(197),
        3,
        2,
        build_three_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_third_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_normal_32_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(517),
        4,
        2,
        build_four_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_fourth_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_normal_32_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(147),
        4,
        3,
        build_four_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

fn run_normal_8_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    reconfigured_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let initial_machine_state = session
        .machine(reconfigured_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let expected_configured_transfer_cycle_count = initial_machine_state.configured_transfer_cycle_count().unwrap();
    let expected_transfer_generation = initial_machine_state.active_transfer_generation().unwrap();
    let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(reconfigured_machine_index).unwrap(), GbaSerialMode::Normal8);
    let reconfigured_control_value = if reconfigured_machine_index == 0 { 0x4080 } else { 0x4082 };

    session
        .write_serial_control(reconfigured_machine_index, reconfigured_control_value)
        .unwrap();

    let reconfigured_machine_state = session
        .machine(reconfigured_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(reconfigured_machine_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_normal_cycle_count(session.machine(reconfigured_machine_index).unwrap(), GbaSerialMode::Normal8,),
        expected_active_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {reconfigured_machine_index} mutate its in-flight Normal8 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(reconfigured_machine_index).unwrap(), GbaSerialMode::Normal8,),
        expected_active_transfer_cycle_count
    );
    assert_eq!(
        session
            .machine(reconfigured_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );

    for machine_index in 0..attached_machine_count {
        if machine_index == reconfigured_machine_index {
            continue;
        }

        assert_eq!(
            active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
            expected_active_transfer_cycle_count
        );
    }
}

fn run_normal_32_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    reconfigured_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    let initial_machine_state = session
        .machine(reconfigured_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let expected_configured_transfer_cycle_count = initial_machine_state.configured_transfer_cycle_count().unwrap();
    let expected_transfer_generation = initial_machine_state.active_transfer_generation().unwrap();
    let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(reconfigured_machine_index).unwrap(), GbaSerialMode::Normal32);
    let reconfigured_control_value = if reconfigured_machine_index == 0 { 0x5080 } else { 0x5082 };

    session
        .write_serial_control(reconfigured_machine_index, reconfigured_control_value)
        .unwrap();

    let reconfigured_machine_state = session
        .machine(reconfigured_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(reconfigured_machine_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_normal_cycle_count(session.machine(reconfigured_machine_index).unwrap(), GbaSerialMode::Normal32,),
        expected_active_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {reconfigured_machine_index} mutate its in-flight Normal32 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(reconfigured_machine_index).unwrap(), GbaSerialMode::Normal32,),
        expected_active_transfer_cycle_count
    );
    assert_eq!(
        session
            .machine(reconfigured_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );

    for machine_index in 0..attached_machine_count {
        if machine_index == reconfigured_machine_index {
            continue;
        }

        assert_eq!(
            active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32,),
            expected_active_transfer_cycle_count
        );
    }
}
