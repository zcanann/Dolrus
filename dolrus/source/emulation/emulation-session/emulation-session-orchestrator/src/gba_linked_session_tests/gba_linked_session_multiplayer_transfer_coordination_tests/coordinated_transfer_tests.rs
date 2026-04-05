use super::super::gba_linked_session_test_support::*;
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
    let mut session = build_four_machine_ready_multiplayer_completion_session(SessionId(334));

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
fn completion_rejects_primary_machine_duplicate_multiplayer_device_id_when_ready_transfers_are_completed() {
    let mut session = build_two_machine_ready_multiplayer_completion_session(SessionId(325));

    assert_eq!(session.set_serial_multiplayer_device_id(0, 1).unwrap(), 1);

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session observed duplicate multiplayer device id 1 while completing a multiplayer transfer"
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        1
    );
    assert_ready_multiplayer_transfers_remain_active(&session, 2);
}

#[test]
fn completion_rejects_second_machine_duplicate_multiplayer_device_id_when_ready_transfers_are_completed() {
    let mut session = build_two_machine_ready_multiplayer_completion_session(SessionId(326));

    assert_eq!(session.set_serial_multiplayer_device_id(1, 0).unwrap(), 0);

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session observed duplicate multiplayer device id 0 while completing a multiplayer transfer"
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        0
    );
    assert_ready_multiplayer_transfers_remain_active(&session, 2);
}

#[test]
fn completion_rejects_primary_machine_out_of_range_multiplayer_device_id_when_ready_transfers_are_completed() {
    let mut session = build_two_machine_ready_multiplayer_completion_session(SessionId(327));

    assert_eq!(session.set_serial_multiplayer_device_id(0, 2).unwrap(), 2);

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session observed multiplayer device id 2 outside the 2 attached machines while completing a multiplayer transfer"
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        2
    );
    assert_ready_multiplayer_transfers_remain_active(&session, 2);
}

#[test]
fn completion_rejects_second_machine_out_of_range_multiplayer_device_id_when_ready_transfers_are_completed() {
    let mut session = build_two_machine_ready_multiplayer_completion_session(SessionId(328));

    assert_eq!(session.set_serial_multiplayer_device_id(1, 2).unwrap(), 2);

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session observed multiplayer device id 2 outside the 2 attached machines while completing a multiplayer transfer"
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        2
    );
    assert_ready_multiplayer_transfers_remain_active(&session, 2);
}

#[test]
fn completion_rejects_primary_machine_multiplayer_connected_count_drift_when_ready_transfers_are_completed() {
    let mut session = build_two_machine_ready_multiplayer_completion_session(SessionId(329));

    session.set_serial_connected_device_count(0, 0).unwrap();

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session expected connected device count 1 for 2 attached machines while completing a multiplayer transfer, but machine 0 reported 0"
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .connected_device_count(),
        0
    );
    assert_ready_multiplayer_transfers_remain_active(&session, 2);
}

#[test]
fn completion_rejects_second_machine_multiplayer_connected_count_drift_when_ready_transfers_are_completed() {
    let mut session = build_two_machine_ready_multiplayer_completion_session(SessionId(330));

    session.set_serial_connected_device_count(1, 0).unwrap();

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session expected connected device count 1 for 2 attached machines while completing a multiplayer transfer, but machine 1 reported 0"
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
    assert_ready_multiplayer_transfers_remain_active(&session, 2);
}

#[test]
fn completion_rejects_duplicate_multiplayer_device_ids_when_ready_transfers_are_completed() {
    let mut session = build_three_machine_active_multiplayer_start_session(SessionId(231));
    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

    for machine_index in 0..3 {
        assert!(
            session
                .advance_serial_transfer_cycles(machine_index, total_cycle_count)
                .unwrap()
        );
    }
    assert_eq!(session.set_serial_multiplayer_device_id(2, 1).unwrap(), 1);

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session observed duplicate multiplayer device id 1 while completing a multiplayer transfer"
    );
    for machine_index in 0..3 {
        assert!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .is_some()
        );
    }
}

#[test]
fn completion_rejects_out_of_range_multiplayer_device_ids_when_ready_transfers_are_completed() {
    let mut session = build_three_machine_active_multiplayer_start_session(SessionId(232));
    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

    for machine_index in 0..3 {
        assert!(
            session
                .advance_serial_transfer_cycles(machine_index, total_cycle_count)
                .unwrap()
        );
    }
    assert_eq!(session.set_serial_multiplayer_device_id(2, 3).unwrap(), 3);

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session observed multiplayer device id 3 outside the 3 attached machines while completing a multiplayer transfer"
    );
    for machine_index in 0..3 {
        assert!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .is_some()
        );
    }
}

#[test]
fn completion_rejects_multiplayer_connected_count_drift_when_ready_transfers_are_completed() {
    let mut session = build_three_machine_active_multiplayer_start_session(SessionId(233));
    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

    for machine_index in 0..3 {
        assert!(
            session
                .advance_serial_transfer_cycles(machine_index, total_cycle_count)
                .unwrap()
        );
    }
    session.set_serial_connected_device_count(2, 1).unwrap();

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session expected connected device count 2 for 3 attached machines while completing a multiplayer transfer, but machine 2 reported 1"
    );
    for machine_index in 0..3 {
        assert!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .is_some()
        );
    }
}

#[test]
fn completion_rejects_fourth_machine_duplicate_multiplayer_device_id_when_ready_transfers_are_completed() {
    let mut session = build_four_machine_ready_multiplayer_completion_session(SessionId(331));

    assert_eq!(session.set_serial_multiplayer_device_id(3, 2).unwrap(), 2);

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session observed duplicate multiplayer device id 2 while completing a multiplayer transfer"
    );
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        2
    );
    assert_ready_multiplayer_transfers_remain_active(&session, 4);
}

#[test]
fn completion_rejects_fourth_machine_multiplayer_connected_count_drift_when_ready_transfers_are_completed() {
    let mut session = build_four_machine_ready_multiplayer_completion_session(SessionId(332));

    session.set_serial_connected_device_count(3, 2).unwrap();

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session expected connected device count 3 for 4 attached machines while completing a multiplayer transfer, but machine 3 reported 2"
    );
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .connected_device_count(),
        2
    );
    assert_ready_multiplayer_transfers_remain_active(&session, 4);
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

#[test]
fn step_surfaces_post_completion_cycle_counts_for_linked_multiplayer_transfers() {
    let session_id = SessionId(102);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2083);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2003);

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let step_outcome = session.step(total_cycle_count + 3).unwrap();

    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(3)
    );
    for machine_index in 0..2 {
        assert_eq!(
            step_outcome
                .machine_step_outcome(machine_index)
                .unwrap()
                .serial_step_outcome()
                .transfer_ready_post_event_cycle_count(),
            Some(3)
        );
    }
}

#[test]
fn step_consumes_post_completion_cycles_for_linked_multiplayer_serial_irqs() {
    run_linked_multiplayer_serial_irq_timing_test("emulation-session-multiplayer-serial-irq-timing-test", SessionId(103), 2, |session| {
        configure_multiplayer_port(session, 0, 0x1111, 0x6083);
        configure_multiplayer_port(session, 1, 0x2222, 0x6003);
    });
}

#[test]
fn step_surfaces_post_completion_cycle_counts_for_three_machine_linked_multiplayer_transfers() {
    let session_id = SessionId(146);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2083);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2003);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2003);

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let step_outcome = session.step(total_cycle_count + 3).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 3);
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(3)
    );
    for machine_index in 0..3 {
        assert_eq!(
            step_outcome
                .machine_step_outcome(machine_index)
                .unwrap()
                .serial_step_outcome()
                .transfer_ready_post_event_cycle_count(),
            Some(3)
        );
    }
}

#[test]
fn step_surfaces_post_completion_cycle_counts_for_four_machine_linked_multiplayer_transfers() {
    let session_id = SessionId(158);
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2083);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2003);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2003);
    configure_multiplayer_port(&mut session, 3, 0x4444, 0x2003);

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let step_outcome = session.step(total_cycle_count + 3).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 4);
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(3)
    );
    for machine_index in 0..4 {
        assert_eq!(
            step_outcome
                .machine_step_outcome(machine_index)
                .unwrap()
                .serial_step_outcome()
                .transfer_ready_post_event_cycle_count(),
            Some(3)
        );
    }
}

#[test]
fn step_consumes_post_completion_cycles_for_three_machine_linked_multiplayer_serial_irqs() {
    run_linked_multiplayer_serial_irq_timing_test(
        "emulation-session-three-machine-multiplayer-serial-irq-timing-test",
        SessionId(147),
        3,
        |session| {
            configure_multiplayer_port(session, 0, 0x1111, 0x6083);
            configure_multiplayer_port(session, 1, 0x2222, 0x6003);
            configure_multiplayer_port(session, 2, 0x3333, 0x6003);
        },
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_four_machine_linked_multiplayer_serial_irqs() {
    run_linked_multiplayer_serial_irq_timing_test(
        "emulation-session-four-machine-multiplayer-serial-irq-timing-test",
        SessionId(159),
        4,
        |session| {
            configure_multiplayer_port(session, 0, 0x1111, 0x6083);
            configure_multiplayer_port(session, 1, 0x2222, 0x6003);
            configure_multiplayer_port(session, 2, 0x3333, 0x6003);
            configure_multiplayer_port(session, 3, 0x4444, 0x6003);
        },
    );
}

fn run_linked_multiplayer_serial_irq_timing_test(
    thread_name: &str,
    session_id: SessionId,
    machine_count: usize,
    configure_ports: impl FnOnce(&mut GbaLinkedSession) + Send + 'static,
) {
    std::thread::Builder::new()
        .name(thread_name.to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let bios_bytes = build_serial_irq_timing_test_bios();
            let program_load_requests = vec![GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes); machine_count];
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            session.step(64).unwrap();
            for machine_index in 0..machine_count {
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .arm7tdmi_register_file()
                        .read_register(7)
                        .unwrap(),
                    0
                );
            }

            configure_ports(&mut session);

            let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
            let transfer_step_outcome = session.step(total_cycle_count + 3).unwrap();

            assert_eq!(transfer_step_outcome.machine_step_outcomes().len(), machine_count);
            assert!(
                transfer_step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer()
            );
            assert_eq!(
                transfer_step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer_post_event_cycle_count(),
                Some(3)
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    transfer_step_outcome
                        .machine_step_outcome(machine_index)
                        .unwrap()
                        .serial_step_outcome()
                        .transfer_ready_post_event_cycle_count(),
                    Some(3)
                );
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .arm7tdmi_register_file()
                        .read_register(7)
                        .unwrap(),
                    0
                );
            }

            session.step(5).unwrap();

            for machine_index in 0..machine_count {
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .arm7tdmi_register_file()
                        .read_register(7)
                        .unwrap(),
                    0x77
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn build_two_machine_ready_multiplayer_completion_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    for machine_index in 0..2 {
        assert!(
            session
                .advance_serial_transfer_cycles(machine_index, total_cycle_count)
                .unwrap()
        );
    }

    session
}

fn build_four_machine_ready_multiplayer_completion_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_four_machine_active_multiplayer_start_session(session_id);
    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

    for machine_index in 0..4 {
        assert!(
            session
                .advance_serial_transfer_cycles(machine_index, total_cycle_count)
                .unwrap()
        );
    }

    session
}

fn assert_ready_multiplayer_transfers_remain_active(
    session: &GbaLinkedSession,
    machine_count: usize,
) {
    for machine_index in 0..machine_count {
        assert!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .is_some()
        );
    }
}
