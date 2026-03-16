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

#[test]
fn step_rejects_primary_normal_transfer_start_after_machine_0_advanced_its_countdown() {
    let session_id = SessionId(106);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);

    assert!(
        !session
            .machine_mut(0)
            .unwrap()
            .advance_serial_transfer_cycles(1)
    );

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a linked Normal8 transfer start after machine 0 has already advanced its countdown"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8), 63);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_diverged_normal_remaining_cycle_counts_after_propagation() {
    let session_id = SessionId(107);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);

    let propagation_step_outcome = session.step(1).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );

    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    assert_eq!(expected_remaining_cycle_count, 63);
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
            "gba linked session observed machine 1 mutate its in-flight Normal8 transfer from Normal8 {{ send_data: 34, remaining_cycle_count: {expected_remaining_cycle_count}, total_cycle_count: 64 }} to Normal8 {{ send_data: 34, remaining_cycle_count: {}, total_cycle_count: 64 }} before the session owner completed it",
            expected_remaining_cycle_count - 1
        )
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count - 1
    );
}

#[test]
fn step_rejects_mutated_normal_8_send_data_after_zero_cycle_propagation() {
    let session_id = SessionId(117);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    let expected_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x22,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x99,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_normal_8_data(0x99)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal8 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x99
    );
}

#[test]
fn step_rejects_primary_mutated_normal_8_send_data_after_zero_cycle_propagation() {
    let session_id = SessionId(119);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    let expected_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x11,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal8 {
        send_data: 0x44,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_normal_8_data(0x44)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 0 mutate its in-flight Normal8 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x44
    );
}

#[test]
fn step_rejects_reconfigured_normal_8_transfer_cycle_counts_after_zero_cycle_propagation() {
    let session_id = SessionId(115);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    let initial_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let expected_configured_transfer_cycle_count = initial_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_1_state.active_transfer_generation().unwrap();
    let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8);

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x4082)
        .unwrap();

    let reconfigured_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(expected_configured_transfer_cycle_count, 512);
    assert_eq!(reconfigured_machine_1_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_active_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal8 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_active_transfer_cycle_count
    );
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
fn step_rejects_mutated_normal_32_send_data_after_zero_cycle_propagation() {
    let session_id = SessionId(118);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
    let expected_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0x5566_7788,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0x99AA_BBCC,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_normal_32_data(0x99AA_BBCC)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal32 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x99AA_BBCC
    );
}

#[test]
fn step_rejects_primary_mutated_normal_32_send_data_after_zero_cycle_propagation() {
    let session_id = SessionId(120);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
    let expected_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0x1122_3344,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Normal32 {
        send_data: 0xAABB_CCDD,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_normal_32_data(0xAABB_CCDD)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 0 mutate its in-flight Normal32 transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0xAABB_CCDD
    );
}

#[test]
fn step_rejects_reconfigured_normal_32_transfer_cycle_counts_after_zero_cycle_propagation() {
    let session_id = SessionId(116);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    let initial_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let expected_configured_transfer_cycle_count = initial_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_1_state.active_transfer_generation().unwrap();
    let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32);

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x5082)
        .unwrap();

    let reconfigured_machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_1_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(expected_configured_transfer_cycle_count, 2_048);
    assert_eq!(reconfigured_machine_1_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32),
        expected_active_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal32 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32),
        expected_active_transfer_cycle_count
    );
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
fn step_rejects_diverged_normal_transfer_cycle_counts_after_propagation() {
    let session_id = SessionId(108);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);

    let propagation_step_outcome = session.step(1).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x5000)
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x5080)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 mutate its in-flight Normal32 transfer from Normal32 { send_data: 1432778632, remaining_cycle_count: 255, total_cycle_count: 256 } to Normal32 { send_data: 1432778632, remaining_cycle_count: 2048, total_cycle_count: 2048 } before the session owner completed it"
    );
    assert_eq!(active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32), 2048);
}

#[test]
fn step_rejects_locally_restarted_normal_8_transfer_after_zero_cycle_propagation() {
    let session_id = SessionId(109);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x4000)
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x4082)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 locally restart its in-flight Normal8 transfer before the session owner completed it"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8), 64);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8), 64);
}

#[test]
fn step_rejects_locally_restarted_normal_32_transfer_after_zero_cycle_propagation() {
    let session_id = SessionId(110);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x5000)
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x5082)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 locally restart its in-flight Normal32 transfer before the session owner completed it"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32), 256);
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

fn active_normal_remaining_cycle_count(
    machine: &GbaMachine,
    transfer_mode: GbaSerialMode,
) -> u32 {
    match (machine.active_serial_transfer().unwrap().unwrap(), transfer_mode) {
        (GbaSerialTransferRequest::Normal8 { remaining_cycle_count, .. }, GbaSerialMode::Normal8)
        | (GbaSerialTransferRequest::Normal32 { remaining_cycle_count, .. }, GbaSerialMode::Normal32) => remaining_cycle_count,
        (GbaSerialTransferRequest::Multiplayer { .. }, _) => panic!("expected an active normal transfer"),
        (active_transfer, _) => panic!("expected an active {:?} transfer, but found {:?}", transfer_mode, active_transfer),
    }
}
