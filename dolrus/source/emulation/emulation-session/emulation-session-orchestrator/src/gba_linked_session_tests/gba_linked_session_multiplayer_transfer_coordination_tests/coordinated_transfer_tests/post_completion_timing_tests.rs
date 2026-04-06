use super::super::super::gba_linked_session_test_support::*;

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
