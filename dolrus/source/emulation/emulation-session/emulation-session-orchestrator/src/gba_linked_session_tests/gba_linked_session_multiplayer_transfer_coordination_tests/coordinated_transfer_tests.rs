use super::super::gba_linked_session_test_support::*;

mod completion_rejection_tests;
mod post_completion_timing_tests;
#[test]
fn step_clears_multiplayer_readiness_when_attached_modes_diverge() {
    let session_id = SessionId(24);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session.write_serial_mode_control(0, 0x0000).unwrap();
    session.write_serial_control(0, 0x2000).unwrap();

    let step_outcome = session.step(0).unwrap();
    let multiplayer_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let gpio_state = session.machine(1).unwrap().serial_port_state().unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 2);
    assert_eq!(multiplayer_state.mode(), GbaSerialMode::Multiplayer);
    assert!(!multiplayer_state.multiplayer_ready());
    assert_eq!(gpio_state.mode(), GbaSerialMode::Gpio);
}

#[test]
fn step_restores_multiplayer_readiness_when_all_attached_machines_match() {
    let session_id = SessionId(25);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session.write_serial_mode_control(0, 0x0000).unwrap();
    session.write_serial_control(0, 0x2000).unwrap();
    session.write_serial_mode_control(1, 0x0000).unwrap();
    session.write_serial_control(1, 0x2000).unwrap();

    session.step(0).unwrap();
    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();

    assert_eq!(machine_0_state.mode(), GbaSerialMode::Multiplayer);
    assert!(machine_0_state.multiplayer_ready());
    assert_eq!(machine_1_state.mode(), GbaSerialMode::Multiplayer);
    assert!(machine_1_state.multiplayer_ready());
}

#[test]
fn step_coordinates_multiplayer_transfers_across_attached_machines() {
    let session_id = SessionId(26);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let step_outcome = session.step(total_cycle_count).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 3);
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );
    assert!(
        !step_outcome
            .machine_step_outcome(0)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );
    assert!(
        !step_outcome
            .machine_step_outcome(1)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );
    assert!(
        !step_outcome
            .machine_step_outcome(2)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );

    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

    assert_eq!(machine_0_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(machine_1_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(machine_2_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_coordinates_multiplayer_transfers_across_four_attached_machines() {
    let session_id = SessionId(150);
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
    configure_multiplayer_port(&mut session, 3, 0x4444, 0x2002);

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let step_outcome = session.step(total_cycle_count).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 4);
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );
    for machine_index in 0..4 {
        assert!(
            !step_outcome
                .machine_step_outcome(machine_index)
                .unwrap()
                .serial_step_outcome()
                .advanced_transfer()
        );
    }

    for machine_index in 0..4 {
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .multiplayer_receive_data(),
            [0x1111, 0x2222, 0x3333, 0x4444]
        );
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

#[test]
fn step_completes_multiplayer_transfers_that_are_already_active_before_tracking() {
    let session_id = SessionId(129);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();
    session.activate_secondary_multiplayer_transfer(2).unwrap();

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let step_outcome = session.step(total_cycle_count).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 3);
    assert!(
        !step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );

    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

    assert_eq!(machine_0_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(machine_1_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(machine_2_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_completes_multiplayer_transfers_that_are_already_ready_before_tracking() {
    let session_id = SessionId(132);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();
    session.activate_secondary_multiplayer_transfer(2).unwrap();

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    assert!(
        session
            .advance_serial_transfer_cycles(0, total_cycle_count)
            .unwrap()
    );
    assert!(
        session
            .advance_serial_transfer_cycles(1, total_cycle_count)
            .unwrap()
    );
    assert!(
        session
            .advance_serial_transfer_cycles(2, total_cycle_count)
            .unwrap()
    );

    let step_outcome = session.step(0).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 3);
    assert!(
        !step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );

    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

    assert_eq!(machine_0_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(machine_1_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(machine_2_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_completes_four_machine_multiplayer_transfers_that_are_already_active_before_tracking() {
    let session_id = SessionId(333);
    let mut session = build_four_machine_active_multiplayer_start_session(session_id);

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let step_outcome = session.step(total_cycle_count).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 4);
    assert!(
        !step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );

    for machine_index in 0..4 {
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .multiplayer_receive_data(),
            [0x1111, 0x2222, 0x3333, 0x4444]
        );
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

#[test]
fn step_completes_four_machine_multiplayer_transfers_that_are_already_ready_before_tracking() {
    let mut session = completion_rejection_tests::build_four_machine_ready_multiplayer_completion_session(SessionId(334));

    let step_outcome = session.step(0).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 4);
    assert!(
        !step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );

    for machine_index in 0..4 {
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .multiplayer_receive_data(),
            [0x1111, 0x2222, 0x3333, 0x4444]
        );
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

#[test]
fn step_advances_multiplayer_transfers_without_completing_them_until_every_machine_is_ready() {
    let session_id = SessionId(31);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let step_outcome = session.step(1).unwrap();

    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert!(
        !step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_ready()
    );
    assert!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_ready()
    );
    assert!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_ready()
    );
    assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()), total_cycle_count - 1);
    assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()), total_cycle_count - 1);
    assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(2).unwrap()), total_cycle_count - 1);
}
