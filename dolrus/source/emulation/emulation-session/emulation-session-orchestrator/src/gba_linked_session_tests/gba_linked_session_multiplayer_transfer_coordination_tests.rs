use super::gba_linked_session_test_support::*;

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

#[test]
fn step_propagates_guest_started_multiplayer_transfers_once_machine_0_exposes_a_fresh_master_transfer() {
    std::thread::Builder::new()
        .name("emulation-session-guest-start-multiplayer-propagation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(235);
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2000);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2000);

            for _step_index in 0..128 {
                let step_outcome = session.step(1).unwrap();
                if !step_outcome
                    .multiplayer_link_step_outcome()
                    .propagated_master_transfer_start()
                {
                    continue;
                }

                let machine_0_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
                let machine_1_cycle_count = active_multiplayer_cycle_count(session.machine(1).unwrap());

                assert!(
                    !step_outcome
                        .multiplayer_link_step_outcome()
                        .completed_transfer()
                );
                assert_eq!(machine_0_cycle_count, machine_1_cycle_count);
                assert_eq!(
                    active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
                    active_multiplayer_remaining_cycle_count(session.machine(1).unwrap())
                );
                return;
            }

            panic!("expected guest execution to expose a fresh multiplayer master transfer that the linked session could propagate");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_keeps_guest_started_multiplayer_transfers_pending_when_machine_step_budget_exceeds_transfer_cycles() {
    std::thread::Builder::new()
        .name("emulation-session-guest-start-multiplayer-same-step-budget-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(241);
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2000);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2000);

            let step_outcome = session.step(20_000).unwrap();
            let machine_0_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
            let machine_1_cycle_count = active_multiplayer_cycle_count(session.machine(1).unwrap());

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
            assert_eq!(machine_0_cycle_count, machine_1_cycle_count);
            assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()), machine_0_cycle_count);
            assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()), machine_1_cycle_count);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_completes_guest_started_multiplayer_transfers_on_a_later_session_owned_step() {
    run_guest_started_multiplayer_later_completion_test(
        "emulation-session-guest-start-multiplayer-later-completion-test",
        SessionId(242),
        &[0x1111, 0x2222],
        &[0x1111, 0x2222, 0xFFFF, 0xFFFF],
    );
}

#[test]
fn step_completes_three_machine_guest_started_multiplayer_transfers_on_a_later_session_owned_step() {
    run_guest_started_multiplayer_later_completion_test(
        "emulation-session-three-machine-guest-start-multiplayer-later-completion-test",
        SessionId(243),
        &[0x1111, 0x2222, 0x3333],
        &[0x1111, 0x2222, 0x3333, 0xFFFF],
    );
}

#[test]
fn step_completes_four_machine_guest_started_multiplayer_transfers_on_a_later_session_owned_step() {
    run_guest_started_multiplayer_later_completion_test(
        "emulation-session-four-machine-guest-start-multiplayer-later-completion-test",
        SessionId(244),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        &[0x1111, 0x2222, 0x3333, 0x4444],
    );
}

#[test]
fn step_rejects_third_machine_connected_count_drift_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-connected-count-drift-test",
        SessionId(245),
        &[0x1111, 0x2222, 0x3333],
        |session| {
            build_guest_started_multiplayer_request_mutation_error_message(session, 2, |session| {
                session.set_serial_connected_device_count(2, 1).unwrap();
            })
        },
        |session| {
            assert_eq!(
                session
                    .machine(2)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .connected_device_count(),
                1
            );
        },
    );
}

#[test]
fn step_rejects_fourth_machine_connected_count_drift_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-connected-count-drift-test",
        SessionId(246),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        |session| {
            build_guest_started_multiplayer_request_mutation_error_message(session, 3, |session| {
                session.set_serial_connected_device_count(3, 2).unwrap();
            })
        },
        |session| {
            assert_eq!(
                session
                    .machine(3)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .connected_device_count(),
                2
            );
        },
    );
}

#[test]
fn step_rejects_third_machine_duplicate_device_id_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-duplicate-device-id-test",
        SessionId(247),
        &[0x1111, 0x2222, 0x3333],
        |session| {
            build_guest_started_multiplayer_request_mutation_error_message(session, 2, |session| {
                assert_eq!(session.set_serial_multiplayer_device_id(2, 1).unwrap(), 1);
            })
        },
        |session| {
            assert_eq!(
                session
                    .machine(2)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_device_id(),
                1
            );
        },
    );
}

#[test]
fn step_rejects_fourth_machine_duplicate_device_id_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-duplicate-device-id-test",
        SessionId(248),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        |session| {
            build_guest_started_multiplayer_request_mutation_error_message(session, 3, |session| {
                assert_eq!(session.set_serial_multiplayer_device_id(3, 2).unwrap(), 2);
            })
        },
        |session| {
            assert_eq!(
                session
                    .machine(3)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_device_id(),
                2
            );
        },
    );
}

#[test]
fn step_rejects_third_machine_out_of_range_device_id_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-out-of-range-device-id-test",
        SessionId(249),
        &[0x1111, 0x2222, 0x3333],
        |session| {
            build_guest_started_multiplayer_request_mutation_error_message(session, 2, |session| {
                assert_eq!(session.set_serial_multiplayer_device_id(2, 3).unwrap(), 3);
            })
        },
        |session| {
            assert_eq!(
                session
                    .machine(2)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_device_id(),
                3
            );
        },
    );
}

#[test]
fn step_rejects_third_machine_send_data_mutation_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-send-data-mutation-test",
        SessionId(250),
        &[0x1111, 0x2222, 0x3333],
        |session| {
            build_guest_started_multiplayer_request_mutation_error_message(session, 2, |session| {
                session.write_serial_multiplayer_send_data(2, 0x4444).unwrap();
            })
        },
        |session| {
            assert_eq!(
                session
                    .machine(2)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_send_data(),
                0x4444
            );
        },
    );
}

#[test]
fn step_rejects_fourth_machine_send_data_mutation_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-send-data-mutation-test",
        SessionId(251),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        |session| {
            build_guest_started_multiplayer_request_mutation_error_message(session, 3, |session| {
                session.write_serial_multiplayer_send_data(3, 0x5555).unwrap();
            })
        },
        |session| {
            assert_eq!(
                session
                    .machine(3)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_send_data(),
                0x5555
            );
        },
    );
}

#[test]
fn step_rejects_third_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        SessionId(252),
        &[0x1111, 0x2222, 0x3333],
        |session| build_guest_started_multiplayer_transfer_cycle_count_mutation_error_message(session, 2, 0x2003),
        |session| {
            let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();
            let configured_transfer_cycle_count = machine_2_state.configured_transfer_cycle_count().unwrap();

            assert_eq!(
                active_multiplayer_cycle_count(session.machine(2).unwrap()),
                active_multiplayer_cycle_count(session.machine(0).unwrap())
            );
            assert_ne!(configured_transfer_cycle_count, active_multiplayer_cycle_count(session.machine(2).unwrap()));
        },
    );
}

#[test]
fn step_rejects_fourth_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        SessionId(253),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        |session| build_guest_started_multiplayer_transfer_cycle_count_mutation_error_message(session, 3, 0x2003),
        |session| {
            let machine_3_state = session.machine(3).unwrap().serial_port_state().unwrap();
            let configured_transfer_cycle_count = machine_3_state.configured_transfer_cycle_count().unwrap();

            assert_eq!(
                active_multiplayer_cycle_count(session.machine(3).unwrap()),
                active_multiplayer_cycle_count(session.machine(0).unwrap())
            );
            assert_ne!(configured_transfer_cycle_count, active_multiplayer_cycle_count(session.machine(3).unwrap()));
        },
    );
}

#[test]
fn step_rejects_third_machine_multiplayer_ready_state_drift_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-ready-state-drift-test",
        SessionId(254),
        &[0x1111, 0x2222, 0x3333],
        |session| build_guest_started_multiplayer_ready_state_mutation_error_message(session, 2, false),
        |session| {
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
                !session
                    .machine(2)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_ready()
            );
        },
    );
}

#[test]
fn step_rejects_fourth_machine_multiplayer_ready_state_drift_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-ready-state-drift-test",
        SessionId(255),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        |session| build_guest_started_multiplayer_ready_state_mutation_error_message(session, 3, false),
        |session| {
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
            assert!(
                !session
                    .machine(3)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_ready()
            );
        },
    );
}

#[test]
fn step_rejects_third_machine_locally_restarted_transfer_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-restart-test",
        SessionId(258),
        &[0x1111, 0x2222, 0x3333],
        |session| build_guest_started_multiplayer_local_restart_error_message(session, 2),
        |session| {
            assert_eq!(session.machine(2).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Multiplayer);
            assert_eq!(
                active_multiplayer_remaining_cycle_count(session.machine(2).unwrap()),
                active_multiplayer_cycle_count(session.machine(2).unwrap())
            );
        },
    );
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_transfer_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-restart-test",
        SessionId(259),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        |session| build_guest_started_multiplayer_local_restart_error_message(session, 3),
        |session| {
            assert_eq!(session.machine(3).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Multiplayer);
            assert_eq!(
                active_multiplayer_remaining_cycle_count(session.machine(3).unwrap()),
                active_multiplayer_cycle_count(session.machine(3).unwrap())
            );
        },
    );
}

#[test]
fn step_rejects_third_machine_mode_switch_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_mode_switch_test(
        "emulation-session-three-machine-guest-start-multiplayer-mode-switch-test",
        SessionId(260),
        &[0x1111, 0x2222, 0x3333],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_mode_switch_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_mode_switch_test(
        "emulation-session-four-machine-guest-start-multiplayer-mode-switch-test",
        SessionId(261),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
    );
}

#[test]
fn step_rejects_third_machine_partial_transfer_disappearance_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
        "emulation-session-three-machine-guest-start-multiplayer-partial-disappearance-test",
        SessionId(256),
        &[0x1111, 0x2222, 0x3333],
        2,
        [0x1111, 0x2222, 0x3333, 0xFFFF],
    );
}

#[test]
fn step_rejects_fully_cleared_guest_started_multiplayer_transfer_before_later_completion() {
    run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test(
        "emulation-session-guest-start-multiplayer-full-disappearance-test",
        SessionId(262),
        &[0x1111, 0x2222],
        [0x1111, 0x2222, 0xFFFF, 0xFFFF],
    );
}

#[test]
fn step_rejects_fully_cleared_three_machine_guest_started_multiplayer_transfer_before_later_completion() {
    run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test(
        "emulation-session-three-machine-guest-start-multiplayer-full-disappearance-test",
        SessionId(263),
        &[0x1111, 0x2222, 0x3333],
        [0x1111, 0x2222, 0x3333, 0xFFFF],
    );
}

#[test]
fn step_rejects_fully_cleared_four_machine_guest_started_multiplayer_transfer_before_later_completion() {
    run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test(
        "emulation-session-four-machine-guest-start-multiplayer-full-disappearance-test",
        SessionId(264),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        [0x1111, 0x2222, 0x3333, 0x4444],
    );
}

#[test]
fn step_rejects_fourth_machine_partial_transfer_disappearance_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
        "emulation-session-four-machine-guest-start-multiplayer-partial-disappearance-test",
        SessionId(257),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
        [0x1111, 0x2222, 0x3333, 0x4444],
    );
}

fn run_guest_started_multiplayer_later_completion_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    expected_receive_data: &[u16; 4],
) {
    let expected_receive_data = *expected_receive_data;

    run_guest_started_multiplayer_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_cycle_count, machine_count| {
            let completion_step_outcome = session.step(coordinated_transfer_cycle_count + 3).unwrap();

            assert_eq!(completion_step_outcome.machine_step_outcomes().len(), machine_count);
            assert!(
                !completion_step_outcome
                    .multiplayer_link_step_outcome()
                    .propagated_master_transfer_start()
            );
            assert!(
                completion_step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer()
            );
            assert_eq!(
                completion_step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer_post_event_cycle_count(),
                Some(3)
            );
            for machine_index in 0..machine_count {
                assert!(
                    !completion_step_outcome
                        .machine_step_outcome(machine_index)
                        .unwrap()
                        .serial_step_outcome()
                        .advanced_transfer()
                );
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .serial_port_state()
                        .unwrap()
                        .multiplayer_receive_data(),
                    expected_receive_data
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
        },
    );
}

fn run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    disappearing_machine_index: usize,
    disappearing_machine_receive_data: [u16; 4],
) {
    run_guest_started_multiplayer_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_cycle_count, machine_count| {
            session
                .finish_serial_transfer(
                    disappearing_machine_index,
                    emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                        received_data: disappearing_machine_receive_data,
                    },
                    None,
                )
                .unwrap();

            let completion_error = session.step(coordinated_transfer_cycle_count + 3).unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed only {} of {} attached machines still reporting an in-flight Multiplayer transfer before the session owner completed it",
                    machine_count - 1,
                    machine_count
                )
            );
            for machine_index in 0..machine_count {
                let active_transfer = session
                    .machine(machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap();

                if machine_index == disappearing_machine_index {
                    assert_eq!(active_transfer, None);
                    continue;
                }

                assert_eq!(
                    active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
                    coordinated_transfer_cycle_count
                );
                assert!(active_transfer.is_some());
            }
        },
    );
}

fn run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    received_data: [u16; 4],
) {
    run_guest_started_multiplayer_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_cycle_count, machine_count| {
            for machine_index in 0..machine_count {
                session
                    .finish_serial_transfer(
                        machine_index,
                        emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer { received_data },
                        None,
                    )
                    .unwrap();
            }

            let completion_error = session.step(coordinated_transfer_cycle_count + 3).unwrap_err();

            assert_eq!(
                completion_error.message(),
                "gba linked session observed an in-flight Multiplayer transfer disappear before the session owner completed it"
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap(),
                    None
                );
            }
        },
    );
}

fn run_guest_started_multiplayer_later_completion_mode_switch_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    switched_machine_index: usize,
) {
    run_guest_started_multiplayer_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_cycle_count, machine_count| {
            let expected_error_message = build_guest_started_multiplayer_mode_switch_error_message(session, switched_machine_index, 0xC000);

            let completion_error = session.step(coordinated_transfer_cycle_count + 3).unwrap_err();

            assert_eq!(completion_error.message(), expected_error_message);
            for machine_index in 0..machine_count {
                let serial_port_state = session
                    .machine(machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap();

                if machine_index == switched_machine_index {
                    assert_eq!(serial_port_state.mode(), GbaSerialMode::JoyBus);
                    continue;
                }

                assert_eq!(serial_port_state.mode(), GbaSerialMode::Multiplayer);
                assert_eq!(
                    active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
                    coordinated_transfer_cycle_count
                );
                assert!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap()
                        .is_some()
                );
            }
        },
    );
}

fn run_guest_started_multiplayer_later_completion_validation_test<MutateSession, AssertMutation>(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    mutate_session: MutateSession,
    assert_mutation: AssertMutation,
) where
    MutateSession: FnOnce(&mut GbaLinkedSession) -> String + Send + 'static,
    AssertMutation: FnOnce(&GbaLinkedSession) + Send + 'static,
{
    run_guest_started_multiplayer_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_cycle_count, machine_count| {
            let expected_error_message = mutate_session(session);

            let completion_error = session.step(coordinated_transfer_cycle_count + 3).unwrap_err();

            assert_eq!(completion_error.message(), expected_error_message);
            for machine_index in 0..machine_count {
                assert_eq!(
                    active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
                    coordinated_transfer_cycle_count
                );
                assert!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap()
                        .is_some()
                );
            }
            assert_mutation(session);
        },
    );
}

fn run_guest_started_multiplayer_later_completion_session_test<TestBody>(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    test_body: TestBody,
) where
    TestBody: FnOnce(&mut GbaLinkedSession, u32, usize) + Send + 'static,
{
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut program_load_requests = Vec::with_capacity(send_data_values.len());
            program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios));
            for _secondary_machine_index in 1..send_data_values.len() {
                program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios));
            }
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_multiplayer_port(&mut session, machine_index, *send_data_value, 0x2000);
            }

            let propagation_step_outcome = session.step(20_000).unwrap();
            let coordinated_transfer_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert!(
                propagation_step_outcome
                    .multiplayer_link_step_outcome()
                    .propagated_master_transfer_start()
            );
            assert!(
                !propagation_step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer()
            );
            for machine_index in 0..send_data_values.len() {
                assert_eq!(
                    active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
                    coordinated_transfer_cycle_count
                );
            }

            test_body(&mut session, coordinated_transfer_cycle_count, send_data_values.len());
        })
        .unwrap()
        .join()
        .unwrap();
}

fn build_guest_started_multiplayer_request_mutation_error_message(
    session: &mut GbaLinkedSession,
    machine_index: usize,
    mutate_session: impl FnOnce(&mut GbaLinkedSession),
) -> String {
    let expected_request = session
        .machine(machine_index)
        .unwrap()
        .active_serial_transfer()
        .unwrap()
        .unwrap();

    mutate_session(session);

    let current_request = session
        .machine(machine_index)
        .unwrap()
        .active_serial_transfer()
        .unwrap()
        .unwrap();

    format!(
        "gba linked session observed machine {machine_index} mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
        expected_request, current_request
    )
}

fn build_guest_started_multiplayer_transfer_cycle_count_mutation_error_message(
    session: &mut GbaLinkedSession,
    machine_index: usize,
    reconfigured_serial_control: u16,
) -> String {
    let initial_machine_state = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let expected_transfer_cycle_count = initial_machine_state.configured_transfer_cycle_count().unwrap();
    let expected_transfer_generation = initial_machine_state.active_transfer_generation().unwrap();

    session
        .write_serial_control(machine_index, reconfigured_serial_control)
        .unwrap();

    let reconfigured_machine_state = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(reconfigured_machine_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_ne!(mutated_transfer_cycle_count, expected_transfer_cycle_count);

    format!(
        "gba linked session observed machine {machine_index} mutate its in-flight Multiplayer transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
    )
}

fn build_guest_started_multiplayer_ready_state_mutation_error_message(
    session: &mut GbaLinkedSession,
    machine_index: usize,
    mutated_ready_state: bool,
) -> String {
    let initial_ready_state = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .multiplayer_ready();

    assert_ne!(initial_ready_state, mutated_ready_state);
    session
        .set_serial_multiplayer_ready(machine_index, mutated_ready_state)
        .unwrap();

    format!(
        "gba linked session observed machine {machine_index} mutate its in-flight Multiplayer ready state from {initial_ready_state} to {mutated_ready_state} before the session owner completed it"
    )
}

fn build_guest_started_multiplayer_local_restart_error_message(
    session: &mut GbaLinkedSession,
    machine_index: usize,
) -> String {
    let initial_transfer_generation = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .active_transfer_generation()
        .unwrap();

    session
        .write_serial_mode_control(machine_index, 0xC000)
        .unwrap();
    session
        .write_serial_mode_control(machine_index, 0x0000)
        .unwrap();
    session.write_serial_control(machine_index, 0x2082).unwrap();

    let restarted_machine_state = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();

    assert_eq!(restarted_machine_state.mode(), GbaSerialMode::Multiplayer);
    assert_ne!(restarted_machine_state.active_transfer_generation(), Some(initial_transfer_generation));

    format!("gba linked session observed machine {machine_index} locally restart its in-flight Multiplayer transfer before the session owner completed it")
}

fn build_guest_started_multiplayer_mode_switch_error_message(
    session: &mut GbaLinkedSession,
    machine_index: usize,
    mode_control_value: u16,
) -> String {
    let initial_mode = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .mode();

    session
        .write_serial_mode_control(machine_index, mode_control_value)
        .unwrap();

    let switched_mode = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .mode();

    assert_eq!(initial_mode, GbaSerialMode::Multiplayer);
    assert_ne!(switched_mode, initial_mode);

    format!(
        "gba linked session observed machine {machine_index} switch serial mode from {:?} to {:?} while a linked Multiplayer transfer was in progress",
        initial_mode, switched_mode
    )
}
