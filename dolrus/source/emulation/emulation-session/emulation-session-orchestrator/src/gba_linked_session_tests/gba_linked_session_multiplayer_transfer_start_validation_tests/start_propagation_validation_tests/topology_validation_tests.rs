use super::super::super::gba_linked_session_test_support::*;
use super::shared::*;

#[test]
fn step_rejects_multiplayer_transfers_when_attached_topology_drifted() {
    let session_id = SessionId(32);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.set_serial_connected_device_count(1, 0).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected connected device count 1 for 2 attached machines before propagating a multiplayer transfer start, but machine 1 reported 0"
    );
}

#[test]
fn step_rejects_second_machine_multiplayer_topology_drift_before_start_propagation_in_three_machine_sessions() {
    run_multiplayer_topology_drift_before_start_propagation_test(SessionId(254), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_primary_machine_multiplayer_topology_drift_before_start_propagation_in_three_machine_sessions() {
    run_multiplayer_topology_drift_before_start_propagation_test(SessionId(611), &[0x1111, 0x2222, 0x3333], 0);
}

#[test]
fn step_rejects_second_machine_multiplayer_topology_drift_before_start_propagation_in_four_machine_sessions() {
    run_multiplayer_topology_drift_before_start_propagation_test(SessionId(255), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_primary_machine_multiplayer_topology_drift_before_start_propagation_in_four_machine_sessions() {
    run_multiplayer_topology_drift_before_start_propagation_test(SessionId(612), &[0x1111, 0x2222, 0x3333, 0x4444], 0);
}

#[test]
fn step_rejects_third_machine_multiplayer_topology_drift_before_start_propagation_in_four_machine_sessions() {
    run_multiplayer_topology_drift_before_start_propagation_test(SessionId(619), &[0x1111, 0x2222, 0x3333, 0x4444], 2);
}

#[test]
fn step_rejects_third_machine_multiplayer_topology_drift_before_start_propagation() {
    run_multiplayer_topology_drift_before_start_propagation_test(SessionId(227), &[0x1111, 0x2222, 0x3333], 2);
}

#[test]
fn step_rejects_fourth_machine_multiplayer_topology_drift_before_start_propagation() {
    run_multiplayer_topology_drift_before_start_propagation_test(SessionId(176), &[0x1111, 0x2222, 0x3333, 0x4444], 3);
}
