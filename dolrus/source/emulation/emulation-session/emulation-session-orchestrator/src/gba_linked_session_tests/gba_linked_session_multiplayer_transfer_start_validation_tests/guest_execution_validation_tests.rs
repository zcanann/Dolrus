use super::super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_session_owner_prepared_multiplayer_mode_switches_after_coordination_was_prepared() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-mode-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(133);
            let bios_bytes = build_serial_mode_control_write_test_bios(0xC000);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes),
                    GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 switch serial mode from Multiplayer to JoyBus after multiplayer coordination was prepared but before the session owner advanced it"
            );
            assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_session_owner_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-owner-send-data-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(223);
            let mutated_send_data_bios = build_serial_multiplayer_send_data_write_test_bios(0x4444);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&mutated_send_data_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

            let expected_request = session
                .machine(0)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .unwrap();
            let mutated_request = match expected_request {
                GbaSerialTransferRequest::Multiplayer {
                    connected_device_count,
                    device_id,
                    remaining_cycle_count,
                    total_cycle_count,
                    ..
                } => GbaSerialTransferRequest::Multiplayer {
                    connected_device_count,
                    device_id,
                    send_data: 0x4444,
                    remaining_cycle_count,
                    total_cycle_count,
                },
                unexpected_request => panic!("expected a prepared multiplayer transfer, found {unexpected_request:?}"),
            };

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine 0 mutate its prepared Multiplayer transfer from {:?} to {:?} before the session owner coordinated it",
                    expected_request, mutated_request
                )
            );
            assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), Some(mutated_request));
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_send_data(),
                0x4444
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_session_owner_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-owner-cycle-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(224);
            let reconfigured_timing_bios = build_serial_control_write_test_bios(0x2003);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&reconfigured_timing_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

            let expected_transfer_cycle_count = session
                .machine(0)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count()
                .unwrap();

            let step_error = session.step(64).unwrap_err();
            let mutated_transfer_cycle_count = session
                .machine(0)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count()
                .unwrap();

            assert_ne!(mutated_transfer_cycle_count, expected_transfer_cycle_count);
            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine 0 mutate its prepared Multiplayer transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner coordinated it"
                )
            );
            assert_eq!(
                active_multiplayer_cycle_count(session.machine(0).unwrap()),
                expected_transfer_cycle_count
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .configured_transfer_cycle_count(),
                Some(mutated_transfer_cycle_count)
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_session_owner_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-owner-clear-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(225);
            let cleared_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000)]);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&cleared_transfer_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 clear its prepared Multiplayer transfer before the session owner coordinated it"
            );
            assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(0).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Multiplayer);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_session_owner_locally_restarted_prepared_multiplayer_transfer_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-owner-restart-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(226);
            let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000), (0x28, 0x2082)]);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&restarted_transfer_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);

            let step_error = session.step(64).unwrap_err();
            let restarted_serial_port_state = session.machine(0).unwrap().serial_port_state().unwrap();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 locally restart its prepared Multiplayer transfer before the session owner coordinated it"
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
            assert!(
                restarted_serial_port_state
                    .active_transfer_generation()
                    .is_some()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_second_machine_mode_switches_after_multiplayer_coordination_was_prepared() {
    run_prepared_secondary_multiplayer_mode_switch_validation_test(
        "emulation-session-multiplayer-second-machine-mode-mutation-test",
        SessionId(410),
        &[0x1111, 0x2222, 0x3333],
        1,
    );
}

#[test]
fn step_rejects_second_machine_mode_switches_after_multiplayer_coordination_was_prepared_in_four_machine_sessions() {
    run_prepared_secondary_multiplayer_mode_switch_validation_test(
        "emulation-session-multiplayer-second-machine-four-machine-mode-mutation-test",
        SessionId(415),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_third_machine_mode_switches_after_multiplayer_coordination_was_prepared() {
    run_prepared_secondary_multiplayer_mode_switch_validation_test(
        "emulation-session-multiplayer-third-machine-mode-mutation-test",
        SessionId(155),
        &[0x1111, 0x2222, 0x3333],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_mode_switches_after_multiplayer_coordination_was_prepared() {
    run_prepared_secondary_multiplayer_mode_switch_validation_test(
        "emulation-session-multiplayer-fourth-machine-mode-mutation-test",
        SessionId(170),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
    );
}

#[test]
fn step_rejects_second_machine_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination() {
    run_prepared_secondary_multiplayer_send_data_mutation_validation_test(
        "emulation-session-multiplayer-second-machine-send-data-mutation-test",
        SessionId(411),
        &[0x1111, 0x2222, 0x3333],
        1,
        0x4444,
    );
}

#[test]
fn step_rejects_second_machine_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination_in_four_machine_sessions() {
    run_prepared_secondary_multiplayer_send_data_mutation_validation_test(
        "emulation-session-multiplayer-second-machine-four-machine-send-data-mutation-test",
        SessionId(416),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
        0x5555,
    );
}

#[test]
fn step_rejects_third_machine_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination() {
    run_prepared_secondary_multiplayer_send_data_mutation_validation_test(
        "emulation-session-multiplayer-third-machine-send-data-mutation-test",
        SessionId(157),
        &[0x1111, 0x2222, 0x3333],
        2,
        0x4444,
    );
}

#[test]
fn step_rejects_fourth_machine_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination() {
    run_prepared_secondary_multiplayer_send_data_mutation_validation_test(
        "emulation-session-multiplayer-fourth-machine-send-data-mutation-test",
        SessionId(171),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
        0x5555,
    );
}

#[test]
fn step_rejects_second_machine_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination() {
    run_prepared_secondary_multiplayer_transfer_cleared_validation_test(
        "emulation-session-multiplayer-second-machine-clear-test",
        SessionId(412),
        &[0x1111, 0x2222, 0x3333],
        1,
    );
}

#[test]
fn step_rejects_second_machine_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination_in_four_machine_sessions() {
    run_prepared_secondary_multiplayer_transfer_cleared_validation_test(
        "emulation-session-multiplayer-second-machine-four-machine-clear-test",
        SessionId(417),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_third_machine_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination() {
    run_prepared_secondary_multiplayer_transfer_cleared_validation_test(
        "emulation-session-multiplayer-third-machine-clear-test",
        SessionId(159),
        &[0x1111, 0x2222, 0x3333],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination() {
    run_prepared_secondary_multiplayer_transfer_cleared_validation_test(
        "emulation-session-multiplayer-fourth-machine-clear-test",
        SessionId(172),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
    );
}

#[test]
fn step_rejects_second_machine_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination() {
    run_prepared_secondary_multiplayer_transfer_timing_reconfigured_validation_test(
        "emulation-session-multiplayer-second-machine-cycle-mutation-test",
        SessionId(413),
        &[0x1111, 0x2222, 0x3333],
        1,
    );
}

#[test]
fn step_rejects_second_machine_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination_in_four_machine_sessions() {
    run_prepared_secondary_multiplayer_transfer_timing_reconfigured_validation_test(
        "emulation-session-multiplayer-second-machine-four-machine-cycle-mutation-test",
        SessionId(418),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_third_machine_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination() {
    run_prepared_secondary_multiplayer_transfer_timing_reconfigured_validation_test(
        "emulation-session-multiplayer-third-machine-cycle-mutation-test",
        SessionId(158),
        &[0x1111, 0x2222, 0x3333],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination() {
    run_prepared_secondary_multiplayer_transfer_timing_reconfigured_validation_test(
        "emulation-session-multiplayer-fourth-machine-cycle-mutation-test",
        SessionId(173),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
    );
}

#[test]
fn step_rejects_second_machine_locally_restarted_prepared_multiplayer_transfer_before_coordination() {
    run_prepared_secondary_multiplayer_local_restart_validation_test(
        "emulation-session-multiplayer-second-machine-restart-test",
        SessionId(414),
        &[0x1111, 0x2222, 0x3333],
        1,
    );
}

#[test]
fn step_rejects_second_machine_locally_restarted_prepared_multiplayer_transfer_before_coordination_in_four_machine_sessions() {
    run_prepared_secondary_multiplayer_local_restart_validation_test(
        "emulation-session-multiplayer-second-machine-four-machine-restart-test",
        SessionId(419),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_third_machine_locally_restarted_prepared_multiplayer_transfer_before_coordination() {
    run_prepared_secondary_multiplayer_local_restart_validation_test(
        "emulation-session-multiplayer-third-machine-restart-test",
        SessionId(160),
        &[0x1111, 0x2222, 0x3333],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_prepared_multiplayer_transfer_before_coordination() {
    run_prepared_secondary_multiplayer_local_restart_validation_test(
        "emulation-session-multiplayer-fourth-machine-restart-test",
        SessionId(174),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
    );
}

#[test]
fn step_rejects_guest_started_secondary_multiplayer_transfers_before_session_propagation() {
    run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test(
        "emulation-session-multiplayer-secondary-start-test",
        SessionId(134),
        &[0x1111, 0x2222],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_multiplayer_transfer_before_session_propagation_in_three_machine_sessions() {
    run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test(
        "emulation-session-multiplayer-second-machine-three-machine-secondary-start-test",
        SessionId(408),
        &[0x1111, 0x2222, 0x3333],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_multiplayer_transfer_before_session_propagation_in_four_machine_sessions() {
    run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test(
        "emulation-session-multiplayer-second-machine-four-machine-secondary-start-test",
        SessionId(409),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_fourth_machine_guest_started_multiplayer_transfer_before_session_propagation() {
    run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test(
        "emulation-session-multiplayer-fourth-machine-secondary-start-test",
        SessionId(175),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_multiplayer_transfer_before_session_propagation() {
    run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test(
        "emulation-session-multiplayer-third-machine-secondary-start-test",
        SessionId(156),
        &[0x1111, 0x2222, 0x3333],
        2,
    );
}

fn run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    guest_started_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let program_load_requests = send_data_values
                .iter()
                .enumerate()
                .map(|(machine_index, _)| {
                    let bios_bytes = if machine_index == guest_started_machine_index {
                        &guest_start_bios
                    } else {
                        &branch_to_self_bios
                    };

                    GbaProgramLoadRequest::new().with_bios_bytes(bios_bytes)
                })
                .collect::<Vec<_>>();
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                let serial_control_value = if machine_index == 0 { 0x2082 } else { 0x2002 };
                configure_multiplayer_port(&mut session, machine_index, *send_data_value, serial_control_value);
            }

            let step_error = session.step(64).unwrap_err();
            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine {guest_started_machine_index} locally start a Multiplayer transfer before the session owner propagated it"
                )
            );

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                let expected_transfer = if machine_index == 0 || machine_index == guest_started_machine_index {
                    Some(GbaSerialTransferRequest::Multiplayer {
                        connected_device_count: (send_data_values.len() - 1) as u8,
                        device_id: machine_index as u8,
                        send_data: *send_data_value,
                        remaining_cycle_count: expected_cycle_count,
                        total_cycle_count: expected_cycle_count,
                    })
                } else {
                    None
                };

                assert_eq!(
                    session.machine(machine_index).unwrap().active_serial_transfer().unwrap(),
                    expected_transfer
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_prepared_secondary_multiplayer_mode_switch_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    switched_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let joybus_mode_bios = build_serial_mode_control_write_test_bios(0xC000);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let program_load_requests = send_data_values
                .iter()
                .enumerate()
                .map(|(machine_index, _)| {
                    let bios_bytes = if machine_index == switched_machine_index {
                        &joybus_mode_bios
                    } else {
                        &branch_to_self_bios
                    };

                    GbaProgramLoadRequest::new().with_bios_bytes(bios_bytes)
                })
                .collect::<Vec<_>>();
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                let serial_control_value = if machine_index == 0 { 0x2082 } else { 0x2002 };
                configure_multiplayer_port(&mut session, machine_index, *send_data_value, serial_control_value);
            }

            let step_error = session.step(64).unwrap_err();
            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine {switched_machine_index} switch serial mode from Multiplayer to JoyBus after multiplayer coordination was prepared but before the session owner advanced it"
                )
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: (send_data_values.len() - 1) as u8,
                    device_id: 0,
                    send_data: send_data_values[0],
                    remaining_cycle_count: expected_cycle_count,
                    total_cycle_count: expected_cycle_count,
                })
            );

            for machine_index in 1..send_data_values.len() {
                assert_eq!(session.machine(machine_index).unwrap().active_serial_transfer().unwrap(), None);

                let expected_mode = if machine_index == switched_machine_index {
                    GbaSerialMode::JoyBus
                } else {
                    GbaSerialMode::Multiplayer
                };
                assert_eq!(session.machine(machine_index).unwrap().serial_port_state().unwrap().mode(), expected_mode);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn build_prepared_secondary_multiplayer_validation_session(
    session_id: SessionId,
    send_data_values: &[u16],
    guest_machine_index: usize,
    guest_machine_bios: &[u8],
) -> GbaLinkedSession {
    let branch_to_self_bios = build_branch_to_self_test_bios();
    let program_load_requests = send_data_values
        .iter()
        .enumerate()
        .map(|(machine_index, _)| {
            let bios_bytes = if machine_index == guest_machine_index {
                guest_machine_bios
            } else {
                &branch_to_self_bios
            };

            GbaProgramLoadRequest::new().with_bios_bytes(bios_bytes)
        })
        .collect::<Vec<_>>();
    let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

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

fn run_prepared_secondary_multiplayer_send_data_mutation_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    mutated_send_data: u16,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let mutated_send_data_bios = build_serial_multiplayer_send_data_write_test_bios(mutated_send_data);
            let mut session = build_prepared_secondary_multiplayer_validation_session(
                session_id,
                &send_data_values,
                mutated_machine_index,
                &mutated_send_data_bios,
            );

            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(mutated_machine_index).unwrap());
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

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine {mutated_machine_index} mutate its prepared Multiplayer transfer from {:?} to {:?} before the session owner coordinated it",
                    expected_request, mutated_request
                )
            );
            assert_eq!(
                session
                    .machine(mutated_machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap(),
                Some(mutated_request)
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
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_prepared_secondary_multiplayer_transfer_cleared_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    cleared_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let cleared_transfer_bios =
                build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000)]);
            let mut session = build_prepared_secondary_multiplayer_validation_session(
                session_id,
                &send_data_values,
                cleared_machine_index,
                &cleared_transfer_bios,
            );
            let expected_secondary_requests = (1..send_data_values.len())
                .map(|machine_index| session.machine(machine_index).unwrap().active_serial_transfer().unwrap())
                .collect::<Vec<_>>();

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine {cleared_machine_index} clear its prepared Multiplayer transfer before the session owner coordinated it"
                )
            );
            assert!(
                session
                    .machine(0)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap()
                    .is_some()
            );

            for (secondary_machine_offset, expected_request) in expected_secondary_requests.iter().enumerate() {
                let machine_index = secondary_machine_offset + 1;
                let active_transfer = session.machine(machine_index).unwrap().active_serial_transfer().unwrap();

                if machine_index == cleared_machine_index {
                    assert_eq!(active_transfer, None);
                } else {
                    assert_eq!(active_transfer, *expected_request);
                }
            }

            assert_eq!(
                session
                    .machine(cleared_machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .mode(),
                GbaSerialMode::Multiplayer
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_prepared_secondary_multiplayer_transfer_timing_reconfigured_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    reconfigured_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let reconfigured_timing_bios = build_serial_control_write_test_bios(0x2003);
            let mut session = build_prepared_secondary_multiplayer_validation_session(
                session_id,
                &send_data_values,
                reconfigured_machine_index,
                &reconfigured_timing_bios,
            );

            let expected_transfer_cycle_count = session
                .machine(reconfigured_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count()
                .unwrap();

            let step_error = session.step(64).unwrap_err();
            let mutated_transfer_cycle_count = session
                .machine(reconfigured_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count()
                .unwrap();

            assert_ne!(mutated_transfer_cycle_count, expected_transfer_cycle_count);
            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine {reconfigured_machine_index} mutate its prepared Multiplayer transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner coordinated it"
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
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_prepared_secondary_multiplayer_local_restart_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    restarted_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let restarted_transfer_bios =
                build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000), (0x28, 0x2082)]);
            let mut session = build_prepared_secondary_multiplayer_validation_session(
                session_id,
                &send_data_values,
                restarted_machine_index,
                &restarted_transfer_bios,
            );

            let expected_request = session
                .machine(restarted_machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .unwrap();
            let expected_transfer_generation = session
                .machine(restarted_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .active_transfer_generation()
                .unwrap();

            let step_error = session.step(64).unwrap_err();
            let restarted_serial_port_state = session.machine(restarted_machine_index).unwrap().serial_port_state().unwrap();

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine {restarted_machine_index} locally restart its prepared Multiplayer transfer before the session owner coordinated it"
                )
            );
            assert_eq!(
                session
                    .machine(restarted_machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap(),
                Some(expected_request)
            );
            assert!(
                restarted_serial_port_state
                    .active_transfer_generation()
                    .unwrap()
                    > expected_transfer_generation
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
