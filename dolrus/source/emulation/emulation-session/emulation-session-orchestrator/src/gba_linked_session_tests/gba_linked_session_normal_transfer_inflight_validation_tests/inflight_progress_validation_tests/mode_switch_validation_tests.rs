use super::super::super::gba_linked_session_normal_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    run_normal_32_mode_switch_inflight_validation_test(SessionId(124), 2, 1, build_two_machine_normal_32_inflight_validation_session);
}

#[test]
fn step_rejects_primary_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    run_normal_32_mode_switch_inflight_validation_test(SessionId(548), 2, 0, build_two_machine_normal_32_inflight_validation_session);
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
fn step_rejects_third_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress_in_four_machine_sessions() {
    run_normal_32_mode_switch_inflight_validation_test(SessionId(515), 4, 2, build_four_machine_normal_32_inflight_session);
}

#[test]
fn step_rejects_fourth_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    run_normal_32_mode_switch_inflight_validation_test(SessionId(156), 4, 3, build_four_machine_normal_32_inflight_session);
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
