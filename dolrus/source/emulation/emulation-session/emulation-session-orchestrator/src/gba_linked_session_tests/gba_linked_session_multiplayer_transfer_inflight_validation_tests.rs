use super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_mutated_multiplayer_send_data_after_zero_cycle_propagation() {
    let session_id = SessionId(111);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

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

    session.write_serial_multiplayer_send_data(1, 0x9999).unwrap();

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

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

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

    session.write_serial_multiplayer_send_data(0, 0x8888).unwrap();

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
fn step_rejects_third_machine_mutated_multiplayer_send_data_after_zero_cycle_propagation() {
    let mut session = build_three_machine_multiplayer_session_after_zero_cycle_propagation(SessionId(161));

    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let expected_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: 2,
        device_id: 2,
        send_data: 0x3333,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: 2,
        device_id: 2,
        send_data: 0x4444,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session.write_serial_multiplayer_send_data(2, 0x4444).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 2 mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(active_multiplayer_cycle_count(session.machine(2).unwrap()), expected_cycle_count);
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_send_data(),
        0x4444
    );
}

#[test]
fn step_rejects_second_machine_mutated_multiplayer_send_data_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_secondary_multiplayer_send_data_mutation_after_zero_cycle_propagation_test(SessionId(231), &[0x1111, 0x2222, 0x3333], 1, 0x4444);
}

#[test]
fn step_rejects_second_machine_mutated_multiplayer_send_data_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_secondary_multiplayer_send_data_mutation_after_zero_cycle_propagation_test(SessionId(232), &[0x1111, 0x2222, 0x3333, 0x4444], 1, 0x5555);
}

#[test]
fn step_rejects_fourth_machine_mutated_multiplayer_send_data_after_zero_cycle_propagation() {
    let mut session = build_four_machine_multiplayer_session_after_zero_cycle_propagation(SessionId(170));

    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let expected_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: 3,
        device_id: 3,
        send_data: 0x4444,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: 3,
        device_id: 3,
        send_data: 0x5555,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session.write_serial_multiplayer_send_data(3, 0x5555).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 3 mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(active_multiplayer_cycle_count(session.machine(3).unwrap()), expected_cycle_count);
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_send_data(),
        0x5555
    );
}

#[test]
fn step_rejects_diverged_multiplayer_remaining_cycle_counts_after_propagation() {
    let session_id = SessionId(113);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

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
    assert!(!session.advance_serial_transfer_cycles(1, 1).unwrap());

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
fn step_rejects_second_machine_diverged_multiplayer_remaining_cycle_counts_after_propagation_in_three_machine_sessions() {
    run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(SessionId(233), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_second_machine_diverged_multiplayer_remaining_cycle_counts_after_propagation_in_four_machine_sessions() {
    run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(SessionId(234), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_third_machine_diverged_multiplayer_remaining_cycle_counts_after_propagation() {
    let session_id = SessionId(165);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);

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
        connected_device_count: 2,
        device_id: 2,
        send_data: 0x3333,
        remaining_cycle_count: expected_remaining_cycle_count,
        total_cycle_count: expected_total_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: 2,
        device_id: 2,
        send_data: 0x3333,
        remaining_cycle_count: expected_remaining_cycle_count - 1,
        total_cycle_count: expected_total_cycle_count,
    };

    assert_eq!(expected_remaining_cycle_count, expected_total_cycle_count - 1);
    assert!(!session.advance_serial_transfer_cycles(2, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 2 mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(2).unwrap()),
        expected_remaining_cycle_count - 1
    );
}

#[test]
fn step_rejects_fourth_machine_diverged_multiplayer_remaining_cycle_counts_after_propagation() {
    let session_id = SessionId(171);
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
    configure_multiplayer_port(&mut session, 3, 0x4444, 0x2002);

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
        connected_device_count: 3,
        device_id: 3,
        send_data: 0x4444,
        remaining_cycle_count: expected_remaining_cycle_count,
        total_cycle_count: expected_total_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: 3,
        device_id: 3,
        send_data: 0x4444,
        remaining_cycle_count: expected_remaining_cycle_count - 1,
        total_cycle_count: expected_total_cycle_count,
    };

    assert_eq!(expected_remaining_cycle_count, expected_total_cycle_count - 1);
    assert!(!session.advance_serial_transfer_cycles(3, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 3 mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(2).unwrap()),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(3).unwrap()),
        expected_remaining_cycle_count - 1
    );
}

#[test]
fn step_rejects_diverged_multiplayer_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    let session_id = SessionId(128);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();

    let expected_remaining_cycle_count = active_multiplayer_remaining_cycle_count(session.machine(0).unwrap());

    assert!(!session.advance_serial_transfer_cycles(1, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine 1 to expose multiplayer remaining cycle count {expected_remaining_cycle_count}, but found {}",
            expected_remaining_cycle_count - 1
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
fn step_rejects_second_machine_diverged_multiplayer_remaining_cycle_counts_when_all_transfers_start_active_before_tracking_in_three_machine_sessions() {
    run_secondary_multiplayer_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(SessionId(235), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_second_machine_diverged_multiplayer_remaining_cycle_counts_when_all_transfers_start_active_before_tracking_in_four_machine_sessions() {
    run_secondary_multiplayer_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
        SessionId(236),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_third_machine_diverged_multiplayer_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    let session_id = SessionId(166);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();
    session.activate_secondary_multiplayer_transfer(2).unwrap();

    let expected_remaining_cycle_count = active_multiplayer_remaining_cycle_count(session.machine(0).unwrap());

    assert!(!session.advance_serial_transfer_cycles(2, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine 2 to expose multiplayer remaining cycle count {expected_remaining_cycle_count}, but found {}",
            expected_remaining_cycle_count - 1
        )
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(2).unwrap()),
        expected_remaining_cycle_count - 1
    );
}

#[test]
fn step_rejects_fourth_machine_diverged_multiplayer_remaining_cycle_counts_when_all_transfers_start_active_before_tracking() {
    let mut session = build_four_machine_active_multiplayer_start_session(SessionId(172));

    let expected_remaining_cycle_count = active_multiplayer_remaining_cycle_count(session.machine(0).unwrap());

    assert!(!session.advance_serial_transfer_cycles(3, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine 3 to expose multiplayer remaining cycle count {expected_remaining_cycle_count}, but found {}",
            expected_remaining_cycle_count - 1
        )
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(2).unwrap()),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(3).unwrap()),
        expected_remaining_cycle_count - 1
    );
}

#[test]
fn step_rejects_multiplayer_connected_device_count_drift_when_all_transfers_start_active_before_tracking() {
    let mut session = build_three_machine_active_multiplayer_start_session(SessionId(228));

    session.set_serial_connected_device_count(2, 1).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected connected device count 2 for 3 attached machines while coordinating already-active multiplayer transfers, but machine 2 reported 1"
    );
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .connected_device_count(),
        1
    );
}

#[test]
fn step_rejects_duplicate_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    let mut session = build_three_machine_active_multiplayer_start_session(SessionId(229));

    assert_eq!(session.set_serial_multiplayer_device_id(2, 1).unwrap(), 1);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed duplicate multiplayer device id 1 while coordinating already-active multiplayer transfers"
    );
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        1
    );
}

#[test]
fn step_rejects_out_of_range_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    let mut session = build_three_machine_active_multiplayer_start_session(SessionId(230));

    assert_eq!(session.set_serial_multiplayer_device_id(2, 3).unwrap(), 3);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed multiplayer device id 3 outside the 3 attached machines while coordinating already-active multiplayer transfers"
    );
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        3
    );
}

#[test]
fn step_rejects_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation() {
    let session_id = SessionId(114);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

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

    session.write_serial_control(1, 0x2003).unwrap();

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
fn step_rejects_second_machine_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(SessionId(237), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_second_machine_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(SessionId(238), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_third_machine_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation() {
    let mut session = build_three_machine_multiplayer_session_after_zero_cycle_propagation(SessionId(162));

    let initial_machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();
    let expected_transfer_cycle_count = initial_machine_2_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_2_state.active_transfer_generation().unwrap();

    session.write_serial_control(2, 0x2003).unwrap();

    let reconfigured_machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_2_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(reconfigured_machine_2_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(active_multiplayer_cycle_count(session.machine(2).unwrap()), expected_transfer_cycle_count);
    assert_ne!(mutated_transfer_cycle_count, expected_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 2 mutate its in-flight Multiplayer transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(active_multiplayer_cycle_count(session.machine(2).unwrap()), expected_transfer_cycle_count);
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );
}

#[test]
fn step_rejects_fourth_machine_reconfigured_multiplayer_transfer_cycle_counts_after_zero_cycle_propagation() {
    let mut session = build_four_machine_multiplayer_session_after_zero_cycle_propagation(SessionId(173));

    let initial_machine_3_state = session.machine(3).unwrap().serial_port_state().unwrap();
    let expected_transfer_cycle_count = initial_machine_3_state
        .configured_transfer_cycle_count()
        .unwrap();
    let expected_transfer_generation = initial_machine_3_state.active_transfer_generation().unwrap();

    session.write_serial_control(3, 0x2003).unwrap();

    let reconfigured_machine_3_state = session.machine(3).unwrap().serial_port_state().unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_3_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(reconfigured_machine_3_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(active_multiplayer_cycle_count(session.machine(3).unwrap()), expected_transfer_cycle_count);
    assert_ne!(mutated_transfer_cycle_count, expected_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 3 mutate its in-flight Multiplayer transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(active_multiplayer_cycle_count(session.machine(3).unwrap()), expected_transfer_cycle_count);
    assert_eq!(
        session
            .machine(3)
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

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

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

    session.write_serial_mode_control(1, 0xC000).unwrap();
    session.write_serial_mode_control(1, 0x0000).unwrap();
    session.write_serial_control(1, 0x2082).unwrap();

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

#[test]
fn step_rejects_second_machine_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(SessionId(239), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_second_machine_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(SessionId(240), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_third_machine_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation() {
    let mut session = build_three_machine_multiplayer_session_after_zero_cycle_propagation(SessionId(163));

    session.write_serial_mode_control(2, 0xC000).unwrap();
    session.write_serial_mode_control(2, 0x0000).unwrap();
    session.write_serial_control(2, 0x2082).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 2 locally restart its in-flight Multiplayer transfer before the session owner completed it"
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
        active_multiplayer_cycle_count(session.machine(0).unwrap())
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()),
        active_multiplayer_cycle_count(session.machine(1).unwrap())
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(2).unwrap()),
        active_multiplayer_cycle_count(session.machine(2).unwrap())
    );
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_multiplayer_transfer_after_zero_cycle_propagation() {
    let mut session = build_four_machine_multiplayer_session_after_zero_cycle_propagation(SessionId(174));

    session.write_serial_mode_control(3, 0xC000).unwrap();
    session.write_serial_mode_control(3, 0x0000).unwrap();
    session.write_serial_control(3, 0x2082).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 3 locally restart its in-flight Multiplayer transfer before the session owner completed it"
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
        active_multiplayer_cycle_count(session.machine(0).unwrap())
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()),
        active_multiplayer_cycle_count(session.machine(1).unwrap())
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(2).unwrap()),
        active_multiplayer_cycle_count(session.machine(2).unwrap())
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(3).unwrap()),
        active_multiplayer_cycle_count(session.machine(3).unwrap())
    );
}

#[test]
fn step_rejects_mutated_multiplayer_ready_state_after_zero_cycle_propagation() {
    let session_id = SessionId(135);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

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

    session.set_serial_multiplayer_ready(1, false).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 mutate its in-flight Multiplayer ready state from true to false before the session owner completed it"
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
        !session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_ready()
    );
}

#[test]
fn step_rejects_second_machine_mutated_multiplayer_ready_state_after_zero_cycle_propagation_in_three_machine_sessions() {
    run_secondary_multiplayer_ready_state_mutation_after_zero_cycle_propagation_test(SessionId(241), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_second_machine_mutated_multiplayer_ready_state_after_zero_cycle_propagation_in_four_machine_sessions() {
    run_secondary_multiplayer_ready_state_mutation_after_zero_cycle_propagation_test(SessionId(242), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_third_machine_mutated_multiplayer_ready_state_after_zero_cycle_propagation() {
    let mut session = build_three_machine_multiplayer_session_after_zero_cycle_propagation(SessionId(164));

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

    session.set_serial_multiplayer_ready(2, false).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 2 mutate its in-flight Multiplayer ready state from true to false before the session owner completed it"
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
        !session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_ready()
    );
}

#[test]
fn step_rejects_fourth_machine_mutated_multiplayer_ready_state_after_zero_cycle_propagation() {
    let mut session = build_four_machine_multiplayer_session_after_zero_cycle_propagation(SessionId(175));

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
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_ready()
    );

    session.set_serial_multiplayer_ready(3, false).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 3 mutate its in-flight Multiplayer ready state from true to false before the session owner completed it"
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
    assert!(
        !session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_ready()
    );
}

#[test]
fn step_rejects_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    let session_id = SessionId(33);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.step(1).unwrap();

    session.write_serial_mode_control(1, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 switch serial mode from Multiplayer to JoyBus while a linked Multiplayer transfer was in progress"
    );
}

#[test]
fn step_rejects_second_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress_in_three_machine_sessions() {
    run_secondary_multiplayer_mode_switch_inflight_validation_test(SessionId(243), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_second_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress_in_four_machine_sessions() {
    run_secondary_multiplayer_mode_switch_inflight_validation_test(SessionId(244), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_third_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    let mut session = build_three_machine_multiplayer_inflight_session(SessionId(152));

    session.write_serial_mode_control(2, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 2 switch serial mode from Multiplayer to JoyBus while a linked Multiplayer transfer was in progress"
    );
}

#[test]
fn step_rejects_fourth_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    let mut session = build_four_machine_multiplayer_inflight_session(SessionId(155));

    session.write_serial_mode_control(3, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 3 switch serial mode from Multiplayer to JoyBus while a linked Multiplayer transfer was in progress"
    );
}

#[test]
fn step_rejects_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(122);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.step(1).unwrap();

    session
        .finish_serial_transfer(
            1,
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0xFFFF, 0xFFFF],
            },
            None,
        )
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 1 of 2 attached machines still reporting an in-flight Multiplayer transfer before the session owner completed it"
    );
    assert!(
        session
            .machine(0)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_second_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them_in_three_machine_sessions() {
    run_secondary_multiplayer_partial_clear_before_completion_validation_test(SessionId(245), &[0x1111, 0x2222, 0x3333], 1);
}

#[test]
fn step_rejects_second_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them_in_four_machine_sessions() {
    run_secondary_multiplayer_partial_clear_before_completion_validation_test(SessionId(246), &[0x1111, 0x2222, 0x3333, 0x4444], 1);
}

#[test]
fn step_rejects_third_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let mut session = build_three_machine_multiplayer_inflight_session(SessionId(153));

    session
        .finish_serial_transfer(
            2,
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0x3333, 0xFFFF],
            },
            None,
        )
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 2 of 3 attached machines still reporting an in-flight Multiplayer transfer before the session owner completed it"
    );
    assert!(
        session
            .machine(0)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert!(
        session
            .machine(1)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fourth_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let mut session = build_four_machine_multiplayer_inflight_session(SessionId(159));

    session
        .finish_serial_transfer(
            3,
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0x3333, 0x4444],
            },
            None,
        )
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 3 of 4 attached machines still reporting an in-flight Multiplayer transfer before the session owner completed it"
    );
    assert!(
        session
            .machine(0)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert!(
        session
            .machine(1)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert!(
        session
            .machine(2)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert_eq!(session.machine(3).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fully_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(123);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.step(1).unwrap();

    session
        .finish_serial_transfer(
            0,
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0xFFFF, 0xFFFF],
            },
            None,
        )
        .unwrap();
    session
        .finish_serial_transfer(
            1,
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0xFFFF, 0xFFFF],
            },
            None,
        )
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Multiplayer transfer disappear before the session owner completed it"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fully_cleared_three_machine_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let mut session = build_three_machine_multiplayer_inflight_session(SessionId(154));

    for machine_index in 0..3 {
        session
            .finish_serial_transfer(
                machine_index,
                emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                    received_data: [0x1111, 0x2222, 0x3333, 0xFFFF],
                },
                None,
            )
            .unwrap();
    }

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Multiplayer transfer disappear before the session owner completed it"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fully_cleared_four_machine_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let mut session = build_four_machine_multiplayer_inflight_session(SessionId(160));

    for machine_index in 0..4 {
        session
            .finish_serial_transfer(
                machine_index,
                emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                    received_data: [0x1111, 0x2222, 0x3333, 0x4444],
                },
                None,
            )
            .unwrap();
    }

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Multiplayer transfer disappear before the session owner completed it"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(3).unwrap().active_serial_transfer().unwrap(), None);
}

fn build_multiplayer_zero_cycle_propagated_validation_session(
    session_id: SessionId,
    send_data_values: &[u16],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, send_data_values.len()).unwrap();

    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        let serial_control_value = if machine_index == 0 { 0x2082 } else { 0x2002 };
        configure_multiplayer_port(&mut session, machine_index, *send_data_value, serial_control_value);
    }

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
}

fn build_multiplayer_inflight_validation_session(
    session_id: SessionId,
    send_data_values: &[u16],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, send_data_values.len()).unwrap();

    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        let serial_control_value = if machine_index == 0 { 0x2082 } else { 0x2002 };
        configure_multiplayer_port(&mut session, machine_index, *send_data_value, serial_control_value);
    }
    session.step(1).unwrap();

    session
}

fn build_active_multiplayer_start_tracking_validation_session(
    session_id: SessionId,
    send_data_values: &[u16],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, send_data_values.len()).unwrap();

    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        let serial_control_value = if machine_index == 0 { 0x2082 } else { 0x2002 };
        configure_multiplayer_port(&mut session, machine_index, *send_data_value, serial_control_value);
    }

    for secondary_machine_index in 1..send_data_values.len() {
        session
            .activate_secondary_multiplayer_transfer(secondary_machine_index)
            .unwrap();
    }

    session
}

fn run_secondary_multiplayer_send_data_mutation_after_zero_cycle_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    mutated_send_data: u16,
) {
    let mut session = build_multiplayer_zero_cycle_propagated_validation_session(session_id, send_data_values);

    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let expected_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: (send_data_values.len() - 1) as u8,
        device_id: mutated_machine_index as u8,
        send_data: send_data_values[mutated_machine_index],
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: (send_data_values.len() - 1) as u8,
        device_id: mutated_machine_index as u8,
        send_data: mutated_send_data,
        remaining_cycle_count: expected_cycle_count,
        total_cycle_count: expected_cycle_count,
    };

    session
        .write_serial_multiplayer_send_data(mutated_machine_index, mutated_send_data)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {mutated_machine_index} mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );
    assert_eq!(
        active_multiplayer_cycle_count(session.machine(mutated_machine_index).unwrap()),
        expected_cycle_count
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_send_data(),
        mutated_send_data
    );
}

fn run_secondary_multiplayer_remaining_cycle_divergence_after_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    diverged_machine_index: usize,
) {
    let mut session = build_multiplayer_inflight_validation_session(session_id, send_data_values);

    let expected_total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let expected_remaining_cycle_count = active_multiplayer_remaining_cycle_count(session.machine(0).unwrap());
    let expected_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: (send_data_values.len() - 1) as u8,
        device_id: diverged_machine_index as u8,
        send_data: send_data_values[diverged_machine_index],
        remaining_cycle_count: expected_remaining_cycle_count,
        total_cycle_count: expected_total_cycle_count,
    };
    let mutated_request = GbaSerialTransferRequest::Multiplayer {
        connected_device_count: (send_data_values.len() - 1) as u8,
        device_id: diverged_machine_index as u8,
        send_data: send_data_values[diverged_machine_index],
        remaining_cycle_count: expected_remaining_cycle_count - 1,
        total_cycle_count: expected_total_cycle_count,
    };

    assert_eq!(expected_remaining_cycle_count, expected_total_cycle_count - 1);
    assert!(
        !session
            .advance_serial_transfer_cycles(diverged_machine_index, 1)
            .unwrap()
    );

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {diverged_machine_index} mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
            expected_request, mutated_request
        )
    );

    for machine_index in 0..send_data_values.len() {
        let expected_machine_remaining_cycle_count = if machine_index == diverged_machine_index {
            expected_remaining_cycle_count - 1
        } else {
            expected_remaining_cycle_count
        };

        assert_eq!(
            active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
            expected_machine_remaining_cycle_count
        );
    }
}

fn run_secondary_multiplayer_remaining_cycle_divergence_when_all_transfers_start_active_before_tracking_test(
    session_id: SessionId,
    send_data_values: &[u16],
    diverged_machine_index: usize,
) {
    let mut session = build_active_multiplayer_start_tracking_validation_session(session_id, send_data_values);

    let expected_remaining_cycle_count = active_multiplayer_remaining_cycle_count(session.machine(0).unwrap());

    assert!(
        !session
            .advance_serial_transfer_cycles(diverged_machine_index, 1)
            .unwrap()
    );

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine {diverged_machine_index} to expose multiplayer remaining cycle count {expected_remaining_cycle_count}, but found {}",
            expected_remaining_cycle_count - 1
        )
    );

    for machine_index in 0..send_data_values.len() {
        let expected_machine_remaining_cycle_count = if machine_index == diverged_machine_index {
            expected_remaining_cycle_count - 1
        } else {
            expected_remaining_cycle_count
        };

        assert_eq!(
            active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
            expected_machine_remaining_cycle_count
        );
    }
}

fn run_secondary_multiplayer_reconfigured_transfer_cycle_count_validation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    reconfigured_machine_index: usize,
) {
    let mut session = build_multiplayer_zero_cycle_propagated_validation_session(session_id, send_data_values);

    let initial_machine_state = session
        .machine(reconfigured_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let expected_transfer_cycle_count = initial_machine_state.configured_transfer_cycle_count().unwrap();
    let expected_transfer_generation = initial_machine_state.active_transfer_generation().unwrap();

    session
        .write_serial_control(reconfigured_machine_index, 0x2003)
        .unwrap();

    let reconfigured_machine_state = session
        .machine(reconfigured_machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(reconfigured_machine_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_eq!(
        active_multiplayer_cycle_count(session.machine(reconfigured_machine_index).unwrap()),
        expected_transfer_cycle_count
    );
    assert_ne!(mutated_transfer_cycle_count, expected_transfer_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {reconfigured_machine_index} mutate its in-flight Multiplayer transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
        )
    );
    assert_eq!(
        active_multiplayer_cycle_count(session.machine(reconfigured_machine_index).unwrap()),
        expected_transfer_cycle_count
    );
    assert_eq!(
        session
            .machine(reconfigured_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(mutated_transfer_cycle_count)
    );
}

fn run_secondary_multiplayer_local_restart_after_zero_cycle_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    restarted_machine_index: usize,
) {
    let mut session = build_multiplayer_zero_cycle_propagated_validation_session(session_id, send_data_values);

    session
        .write_serial_mode_control(restarted_machine_index, 0xC000)
        .unwrap();
    session
        .write_serial_mode_control(restarted_machine_index, 0x0000)
        .unwrap();
    session
        .write_serial_control(restarted_machine_index, 0x2082)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {restarted_machine_index} locally restart its in-flight Multiplayer transfer before the session owner completed it"
        )
    );

    for machine_index in 0..send_data_values.len() {
        assert_eq!(
            active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
            active_multiplayer_cycle_count(session.machine(machine_index).unwrap())
        );
    }
}

fn run_secondary_multiplayer_ready_state_mutation_after_zero_cycle_propagation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
) {
    let mut session = build_multiplayer_zero_cycle_propagated_validation_session(session_id, send_data_values);

    for machine_index in 0..send_data_values.len() {
        assert!(
            session
                .machine(machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .multiplayer_ready()
        );
    }

    session
        .set_serial_multiplayer_ready(mutated_machine_index, false)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {mutated_machine_index} mutate its in-flight Multiplayer ready state from true to false before the session owner completed it"
        )
    );

    for machine_index in 0..send_data_values.len() {
        let expected_ready_state = machine_index != mutated_machine_index;
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .multiplayer_ready(),
            expected_ready_state
        );
    }
}

fn run_secondary_multiplayer_mode_switch_inflight_validation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    switched_machine_index: usize,
) {
    let mut session = build_multiplayer_inflight_validation_session(session_id, send_data_values);

    session
        .write_serial_mode_control(switched_machine_index, 0xC000)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine {switched_machine_index} switch serial mode from Multiplayer to JoyBus while a linked Multiplayer transfer was in progress"
        )
    );
}

fn run_secondary_multiplayer_partial_clear_before_completion_validation_test(
    session_id: SessionId,
    send_data_values: &[u16],
    cleared_machine_index: usize,
) {
    let mut session = build_multiplayer_inflight_validation_session(session_id, send_data_values);

    session
        .finish_serial_transfer(
            cleared_machine_index,
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: build_multiplayer_received_data(send_data_values),
            },
            None,
        )
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed only {} of {} attached machines still reporting an in-flight Multiplayer transfer before the session owner completed it",
            send_data_values.len() - 1,
            send_data_values.len()
        )
    );

    for machine_index in 0..send_data_values.len() {
        let expected_active_transfer = machine_index != cleared_machine_index;
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .is_some(),
            expected_active_transfer
        );
    }
}

fn build_multiplayer_received_data(send_data_values: &[u16]) -> [u16; 4] {
    let mut received_data = [0xFFFF; 4];
    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        received_data[machine_index] = *send_data_value;
    }

    received_data
}
