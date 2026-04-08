use super::super::super::gba_linked_session_normal_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_cleared_linked_transfers_before_the_session_owner_completes_them() {
    run_normal_8_partial_clear_before_completion_validation_test(SessionId(34), 2, 1, build_two_machine_normal_8_inflight_validation_session);
}

#[test]
fn step_rejects_primary_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them() {
    run_normal_8_partial_clear_before_completion_validation_test(SessionId(549), 2, 0, build_two_machine_normal_8_inflight_validation_session);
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
fn step_rejects_third_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them_in_four_machine_sessions() {
    run_normal_8_partial_clear_before_completion_validation_test(SessionId(514), 4, 2, build_four_machine_normal_8_inflight_session);
}

#[test]
fn step_rejects_fourth_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them() {
    run_normal_8_partial_clear_before_completion_validation_test(SessionId(157), 4, 3, build_four_machine_normal_8_inflight_session);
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
