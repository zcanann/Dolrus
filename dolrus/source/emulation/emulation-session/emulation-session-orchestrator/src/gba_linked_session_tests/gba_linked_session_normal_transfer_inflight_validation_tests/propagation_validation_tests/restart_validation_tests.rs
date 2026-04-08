use super::super::super::gba_linked_session_normal_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;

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
fn step_rejects_primary_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation() {
    run_normal_8_local_restart_after_zero_cycle_propagation_test(SessionId(552), 2, 0, build_two_machine_normal_8_zero_cycle_propagated_validation_session);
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
fn step_rejects_third_machine_locally_restarted_normal_8_transfer_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_normal_8_local_restart_after_zero_cycle_propagation_test(SessionId(518), 4, 2, build_four_machine_normal_8_session_after_zero_cycle_propagation);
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
fn step_rejects_primary_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation() {
    run_normal_32_local_restart_after_zero_cycle_propagation_test(SessionId(553), 2, 0, build_two_machine_normal_32_zero_cycle_propagated_validation_session);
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
fn step_rejects_third_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_normal_32_local_restart_after_zero_cycle_propagation_test(SessionId(519), 4, 2, build_four_machine_normal_32_session_after_zero_cycle_propagation);
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_normal_32_transfer_after_zero_cycle_propagation() {
    run_normal_32_local_restart_after_zero_cycle_propagation_test(SessionId(148), 4, 3, build_four_machine_normal_32_session_after_zero_cycle_propagation);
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
