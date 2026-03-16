use super::gba_linked_session_test_support::*;

#[test]
fn step_clears_multiplayer_readiness_when_attached_modes_diverge() {
    let session_id = SessionId(24);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0x0000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_control(0x2000)
        .unwrap();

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

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0x0000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_control(0x2000)
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .write_serial_mode_control(0x0000)
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x2000)
        .unwrap();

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

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    configure_multiplayer_port(session.machine_mut(2).unwrap(), 0x3333, 0x2002);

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
fn step_advances_multiplayer_transfers_without_completing_them_until_every_machine_is_ready() {
    let session_id = SessionId(31);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    configure_multiplayer_port(session.machine_mut(2).unwrap(), 0x3333, 0x2002);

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
    assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()), total_cycle_count - 1);
    assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()), total_cycle_count - 1);
    assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(2).unwrap()), total_cycle_count - 1);
}

#[test]
fn step_surfaces_post_completion_cycle_counts_for_linked_multiplayer_transfers() {
    let session_id = SessionId(102);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2083);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2003);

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
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-serial-irq-timing-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(103);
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

            configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x6083);
            configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x6003);

            let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
            let transfer_step_outcome = session.step(total_cycle_count + 3).unwrap();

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

#[test]
fn step_rejects_multiplayer_transfers_when_attached_topology_drifted() {
    let session_id = SessionId(32);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    session
        .machine_mut(1)
        .unwrap()
        .set_serial_connected_device_count(0)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected connected device count 1 for 2 attached machines before propagating a multiplayer transfer start, but machine 1 reported 0"
    );
}

#[test]
fn step_rejects_mutated_multiplayer_send_data_after_zero_cycle_propagation() {
    let session_id = SessionId(111);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);

    let propagation_step_outcome = session.step(0).unwrap();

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

    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let expected_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: 1,
        device_id: 1,
        send_data: 0x2222,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: 1,
        device_id: 1,
        send_data: 0x9999,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_multiplayer_send_data(0x9999)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(active_multiplayer_cycle_count(session.machine(1).unwrap()), expected_cycle_count);
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_send_data(),
        0x9999
    );
}

#[test]
fn step_rejects_primary_mutated_multiplayer_send_data_after_zero_cycle_propagation() {
    let session_id = SessionId(121);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);

    let propagation_step_outcome = session.step(0).unwrap();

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

    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let expected_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: 1,
        device_id: 0,
        send_data: 0x1111,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: 1,
        device_id: 0,
        send_data: 0x8888,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_multiplayer_send_data(0x8888)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 0 mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(active_multiplayer_cycle_count(session.machine(0).unwrap()), expected_cycle_count);
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_send_data(),
        0x8888
    );
}

#[test]
fn step_rejects_diverged_multiplayer_remaining_cycle_counts_after_propagation() {
    let session_id = SessionId(113);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);

    let propagation_step_outcome = session.step(1).unwrap();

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

    let expected_total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let expected_remaining_cycle_count = active_multiplayer_remaining_cycle_count(session.machine(0).unwrap());
    let expected_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: 1,
        device_id: 1,
        send_data: 0x2222,
        remaining_cycle_count: expected_remaining_cycle_count,
        total_cycle_count: expected_total_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: 1,
        device_id: 1,
        send_data: 0x2222,
        remaining_cycle_count: expected_remaining_cycle_count - 1,
        total_cycle_count: expected_total_cycle_count,
    };

    assert_eq!(expected_remaining_cycle_count, expected_total_cycle_count - 1);
    assert!(
        !session
            .machine_mut(1)
            .unwrap()
            .advance_serial_transfer_cycles(1)
    );

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()),
        expected_remaining_cycle_count - 1
    );
}

#[test]
fn step_rejects_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation() {
    let session_id = SessionId(114);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);

    let propagation_step_outcome = session.step(0).unwrap();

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

    let initial_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let expected_transfer_cycle_count = initial_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_1_state.active_transfer_generation().unwrap();

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x2003)
        .unwrap();

    let reconfigured_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(reconfigured_machine_1_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(active_multiplayer_cycle_count(session.machine(1).unwrap()), expected_transfer_cycle_count);
    assert_ne!(mutated_transfer_cycle_count, expected_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Multiplayer transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(active_multiplayer_cycle_count(session.machine(1).unwrap()), expected_transfer_cycle_count);
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );
}

#[test]
fn step_rejects_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation() {
    let session_id = SessionId(112);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);

    let propagation_step_outcome = session.step(0).unwrap();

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

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_mode_control(0xC000)
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .write_serial_mode_control(0x0000)
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x2082)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 locally restart its in-flight Multiplayer transfer before the session owner completed it"
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
        active_multiplayer_cycle_count(session.machine(0).unwrap())
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()),
        active_multiplayer_cycle_count(session.machine(1).unwrap())
    );
}
