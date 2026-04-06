use super::super::gba_linked_session_test_support::*;

#[test]
fn step_consumes_post_completion_cycles_for_linked_normal_8_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-normal-8-serial-irq-timing-test",
        SessionId(104),
        2,
        GbaSerialMode::Normal8,
        |session| {
            configure_normal_8_port(session, 0, 0x11, 0x4082);
            configure_normal_8_port(session, 1, 0x22, 0x4000);
        },
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_linked_normal_32_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-normal-32-serial-irq-timing-test",
        SessionId(105),
        2,
        GbaSerialMode::Normal32,
        |session| {
            configure_normal_32_port(session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
        },
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_three_machine_linked_normal_8_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-three-machine-normal-8-serial-irq-timing-test",
        SessionId(144),
        3,
        GbaSerialMode::Normal8,
        |session| {
            configure_normal_8_port(session, 0, 0x11, 0x4082);
            configure_normal_8_port(session, 1, 0x22, 0x4000);
            configure_normal_8_port(session, 2, 0x33, 0x4000);
        },
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_three_machine_linked_normal_32_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-three-machine-normal-32-serial-irq-timing-test",
        SessionId(145),
        3,
        GbaSerialMode::Normal32,
        |session| {
            configure_normal_32_port(session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(session, 2, 0x99AA_BBCC, 0x5000);
        },
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_four_machine_linked_normal_8_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-four-machine-normal-8-serial-irq-timing-test",
        SessionId(156),
        4,
        GbaSerialMode::Normal8,
        |session| {
            configure_normal_8_port(session, 0, 0x11, 0x4082);
            configure_normal_8_port(session, 1, 0x22, 0x4000);
            configure_normal_8_port(session, 2, 0x33, 0x4000);
            configure_normal_8_port(session, 3, 0x44, 0x4000);
        },
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_four_machine_linked_normal_32_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-four-machine-normal-32-serial-irq-timing-test",
        SessionId(157),
        4,
        GbaSerialMode::Normal32,
        |session| {
            configure_normal_32_port(session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(session, 2, 0x99AA_BBCC, 0x5000);
            configure_normal_32_port(session, 3, 0xDDEE_F011, 0x5000);
        },
    );
}

fn run_linked_normal_serial_irq_timing_test(
    thread_name: &str,
    session_id: SessionId,
    machine_count: usize,
    transfer_mode: GbaSerialMode,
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

            let total_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), transfer_mode);
            let transfer_step_outcome = session.step(total_cycle_count + 3).unwrap();

            assert_eq!(transfer_step_outcome.machine_step_outcomes().len(), machine_count);
            assert!(
                transfer_step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
            );
            assert!(
                transfer_step_outcome
                    .normal_link_step_outcome()
                    .completed_transfer()
            );
            assert_eq!(
                transfer_step_outcome
                    .normal_link_step_outcome()
                    .completed_transfer_mode(),
                Some(transfer_mode)
            );
            assert_eq!(
                transfer_step_outcome
                    .normal_link_step_outcome()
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
