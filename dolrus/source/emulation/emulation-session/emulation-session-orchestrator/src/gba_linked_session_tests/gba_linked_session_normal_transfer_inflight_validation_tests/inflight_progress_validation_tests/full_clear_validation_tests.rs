use super::super::super::gba_linked_session_normal_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;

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
