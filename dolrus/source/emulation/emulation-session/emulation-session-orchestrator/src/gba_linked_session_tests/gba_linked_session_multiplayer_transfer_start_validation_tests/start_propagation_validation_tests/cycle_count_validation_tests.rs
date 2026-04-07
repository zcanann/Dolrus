use super::super::super::gba_linked_session_test_support::*;
use super::shared::*;

#[test]
fn step_rejects_second_machine_diverged_multiplayer_transfer_cycle_counts_before_start_propagation() {
    run_diverged_multiplayer_transfer_cycle_count_before_start_propagation_test(SessionId(453), &[0x1111, 0x2222], 1);
}

#[test]
fn step_rejects_diverged_multiplayer_transfer_cycle_counts_before_start_propagation() {
    let session_id = SessionId(127);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2003);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);

    let master_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let diverged_machine_1_cycle_count = session
        .machine(1)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .configured_transfer_cycle_count()
        .unwrap();

    assert_ne!(diverged_machine_1_cycle_count, master_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine 1 to expose multiplayer transfer cycle count {master_cycle_count}, but found {diverged_machine_1_cycle_count}"
        )
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(diverged_machine_1_cycle_count)
    );
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_third_machine_diverged_multiplayer_transfer_cycle_counts_before_start_propagation() {
    run_diverged_multiplayer_transfer_cycle_count_before_start_propagation_test(SessionId(454), &[0x1111, 0x2222, 0x3333], 2);
}

#[test]
fn step_rejects_second_machine_diverged_multiplayer_transfer_cycle_counts_before_start_propagation_in_four_machine_sessions() {
    run_diverged_multiplayer_transfer_cycle_count_before_start_propagation_test(SessionId(259), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_third_machine_diverged_multiplayer_transfer_cycle_counts_before_start_propagation_in_four_machine_sessions() {
    run_diverged_multiplayer_transfer_cycle_count_before_start_propagation_test(SessionId(455), &[0x1111, 0x2222, 0x3333, 0x4444], 2);
}

#[test]
fn step_rejects_fourth_machine_diverged_multiplayer_transfer_cycle_counts_before_start_propagation() {
    run_diverged_multiplayer_transfer_cycle_count_before_start_propagation_test(SessionId(178), &[0x1111, 0x2222, 0x3333, 0x4444], 3);
}
