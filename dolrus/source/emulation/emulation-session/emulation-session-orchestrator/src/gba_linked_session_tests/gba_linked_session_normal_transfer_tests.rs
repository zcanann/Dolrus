use super::gba_linked_session_test_support::*;

#[test]
fn step_coordinates_normal_8_transfers_across_attached_machines() {
    let session_id = SessionId(27);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);
    configure_normal_8_secondary_port(session.machine_mut(2).unwrap(), 0x33, 0x4000);

    let step_outcome = session.step(64).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 3);
    assert!(
        step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_mode(),
        Some(GbaSerialMode::Normal8)
    );
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );
    assert!(
        step_outcome
            .machine_step_outcome(0)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );
    assert!(
        step_outcome
            .machine_step_outcome(1)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );
    assert!(
        step_outcome
            .machine_step_outcome(2)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );

    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0xFF
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x11
    );
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x22
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_coordinates_normal_32_transfers_across_attached_machines() {
    let session_id = SessionId(28);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);

    let step_outcome = session.step(256).unwrap();

    assert!(
        step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_mode(),
        Some(GbaSerialMode::Normal32)
    );
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0xFFFF_FFFF
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x1122_3344
    );
}

#[test]
fn step_surfaces_post_completion_cycle_counts_for_linked_normal_32_transfers() {
    let session_id = SessionId(101);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);

    let step_outcome = session.step(259).unwrap();

    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(3)
    );
    assert_eq!(
        step_outcome
            .machine_step_outcome(0)
            .unwrap()
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(3)
    );
    assert_eq!(
        step_outcome
            .machine_step_outcome(1)
            .unwrap()
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(3)
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_linked_normal_8_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-normal-8-serial-irq-timing-test",
        SessionId(104),
        GbaSerialMode::Normal8,
        |session| {
            configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
            configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);
        },
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_linked_normal_32_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-normal-32-serial-irq-timing-test",
        SessionId(105),
        GbaSerialMode::Normal32,
        |session| {
            configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
            configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);
        },
    );
}

#[test]
fn step_rejects_normal_transfer_mode_mismatches_before_machine_state_advances() {
    let session_id = SessionId(29);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x55, 0x4000);

    let step_error = session.step(128).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot coordinate an active Normal32 transfer because machine 1 is configured for Normal8"
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal32 {
            send_data: 0x1122_3344,
            remaining_cycle_count: 256,
            total_cycle_count: 256,
        })
    );
}

#[test]
fn step_rejects_secondary_started_normal_transfers_before_machine_state_advances() {
    let session_id = SessionId(30);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_secondary_port(session.machine_mut(0).unwrap(), 0x11, 0x4000);
    configure_normal_8_primary_port(session.machine_mut(1).unwrap(), 0x22, 0x4082);

    let step_error = session.step(64).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a linked Normal8 transfer because machine 1 became active before machine 0"
    );
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x22,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
}

fn run_linked_normal_serial_irq_timing_test(
    thread_name: &str,
    session_id: SessionId,
    transfer_mode: GbaSerialMode,
    configure_ports: impl FnOnce(&mut GbaLinkedSession) + Send + 'static,
) {
    std::thread::Builder::new()
        .name(thread_name.to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let bios_bytes = build_serial_irq_timing_test_bios();
            let mut session = GbaLinkedSession::from_loaded_machines(
                session_id,
                vec![
                    GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes)).unwrap(),
                    GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes)).unwrap(),
                ],
            )
            .unwrap();

            session.step(64).unwrap();
            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(7)
                    .unwrap(),
                0
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(7)
                    .unwrap(),
                0
            );

            configure_ports(&mut session);

            let total_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), transfer_mode);
            let transfer_step_outcome = session.step(total_cycle_count + 3).unwrap();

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
            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(7)
                    .unwrap(),
                0
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(7)
                    .unwrap(),
                0
            );

            session.step(5).unwrap();

            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(7)
                    .unwrap(),
                0x77
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(7)
                    .unwrap(),
                0x77
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

fn active_normal_cycle_count(
    machine: &GbaMachine,
    transfer_mode: GbaSerialMode,
) -> u32 {
    match (machine.active_serial_transfer().unwrap().unwrap(), transfer_mode) {
        (GbaSerialTransferRequest::Normal8 { total_cycle_count, .. }, GbaSerialMode::Normal8)
        | (GbaSerialTransferRequest::Normal32 { total_cycle_count, .. }, GbaSerialMode::Normal32) => total_cycle_count,
        (GbaSerialTransferRequest::Multiplayer { .. }, _) => panic!("expected an active normal transfer"),
        (active_transfer, _) => panic!("expected an active {:?} transfer, but found {:?}", transfer_mode, active_transfer),
    }
}
