use super::super::gba_linked_session_test_support::*;
use super::shared::*;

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
fn step_rejects_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_normal_8_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(115),
        2,
        1,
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
fn step_rejects_fourth_machine_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_normal_8_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(193),
        4,
        3,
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
fn step_rejects_fourth_machine_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation() {
    run_normal_32_transfer_cycle_count_reconfiguration_after_zero_cycle_propagation_test(
        SessionId(147),
        4,
        3,
        build_four_machine_normal_32_session_after_zero_cycle_propagation,
    );
}

#[test]
fn step_rejects_locally_restarted_normal_transfer_that_diverges_cycle_counts_after_propagation() {
    let mut session = build_two_machine_normal_32_inflight_validation_session(SessionId(108));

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
    run_normal_8_local_restart_after_zero_cycle_propagation_test(SessionId(109), 2, 1, build_two_machine_normal_8_zero_cycle_propagated_validation_session);
}

#[test]
fn step_rejects_second_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_normal_8_local_restart_after_zero_cycle_propagation_test(SessionId(485), 3, 1, build_three_machine_normal_8_session_after_zero_cycle_propagation);
}

#[test]
fn step_rejects_second_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_normal_8_local_restart_after_zero_cycle_propagation_test(SessionId(486), 4, 1, build_four_machine_normal_8_session_after_zero_cycle_propagation);
}

#[test]
fn step_rejects_third_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation() {
    run_normal_8_local_restart_after_zero_cycle_propagation_test(SessionId(194), 3, 2, build_three_machine_normal_8_session_after_zero_cycle_propagation);
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation() {
    run_normal_8_local_restart_after_zero_cycle_propagation_test(SessionId(195), 4, 3, build_four_machine_normal_8_session_after_zero_cycle_propagation);
}

#[test]
fn step_rejects_locally_restarted_normal_32_transfer_after_zero_cycle_propagation() {
    run_normal_32_local_restart_after_zero_cycle_propagation_test(SessionId(110), 2, 1, build_two_machine_normal_32_zero_cycle_propagated_validation_session);
}

#[test]
fn step_rejects_second_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_normal_32_local_restart_after_zero_cycle_propagation_test(SessionId(487), 3, 1, build_three_machine_normal_32_session_after_zero_cycle_propagation);
}

#[test]
fn step_rejects_second_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_normal_32_local_restart_after_zero_cycle_propagation_test(SessionId(488), 4, 1, build_four_machine_normal_32_session_after_zero_cycle_propagation);
}

#[test]
fn step_rejects_third_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation() {
    run_normal_32_local_restart_after_zero_cycle_propagation_test(SessionId(198), 3, 2, build_three_machine_normal_32_session_after_zero_cycle_propagation);
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation() {
    run_normal_32_local_restart_after_zero_cycle_propagation_test(SessionId(148), 4, 3, build_four_machine_normal_32_session_after_zero_cycle_propagation);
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

    session
        .write_serial_control(reconfigured_machine_index, 0x4082)
        .unwrap();

    let reconfigured_machine_state = session
        .machine(reconfigured_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(expected_configured_transfer_cycle_count, 512);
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

    session
        .write_serial_control(reconfigured_machine_index, 0x5082)
        .unwrap();

    let reconfigured_machine_state = session
        .machine(reconfigured_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(expected_configured_transfer_cycle_count, 2_048);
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

fn run_normal_8_local_restart_after_zero_cycle_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    restarted_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session
        .write_serial_control(restarted_machine_index, 0x4000)
        .unwrap();
    session
        .write_serial_control(restarted_machine_index, 0x4082)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {restarted_machine_index} locally restart its in-flight Normal8 transfer before the session owner completed it"
        )
    );

    for machine_index in 0..attached_machine_count {
        assert_eq!(
            active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8,),
            64
        );
    }
}

fn run_normal_32_local_restart_after_zero_cycle_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    restarted_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session
        .write_serial_control(restarted_machine_index, 0x5000)
        .unwrap();
    session
        .write_serial_control(restarted_machine_index, 0x5082)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {restarted_machine_index} locally restart its in-flight Normal32 transfer before the session owner completed it"
        )
    );

    for machine_index in 0..attached_machine_count {
        assert_eq!(
            active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32,),
            256
        );
    }
}
