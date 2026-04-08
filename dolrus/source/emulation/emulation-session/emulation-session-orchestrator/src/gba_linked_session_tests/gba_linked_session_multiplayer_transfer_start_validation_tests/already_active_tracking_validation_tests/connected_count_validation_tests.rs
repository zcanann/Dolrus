use super::super::super::gba_linked_session_test_support::*;
use super::shared::*;

#[test]
fn step_rejects_second_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(SessionId(252), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_primary_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(SessionId(578), &[0x1111, 0x2222, 0x3333], 0);
}

#[test]
fn step_rejects_second_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(SessionId(253), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_primary_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(SessionId(579), &[0x1111, 0x2222, 0x3333, 0x4444], 0);
}

#[test]
fn step_rejects_third_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking() {
    run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(SessionId(231), &[0x1111, 0x2222, 0x3333], 2);
}

#[test]
fn step_rejects_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(131);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();
    session.set_serial_connected_device_count(1, 0).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected connected device count 1 for 2 attached machines while coordinating already-active multiplayer transfers, but machine 1 reported 0"
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .connected_device_count(),
        0
    );
}

#[test]
fn step_rejects_primary_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking() {
    run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(SessionId(580), &[0x1111, 0x2222], 0);
}

#[test]
fn step_rejects_fourth_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking() {
    run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(SessionId(180), &[0x1111, 0x2222, 0x3333, 0x4444], 3);
}

#[test]
fn step_rejects_third_machine_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking_test(SessionId(263), &[0x1111, 0x2222, 0x3333, 0x4444], 2);
}
