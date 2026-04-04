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
fn step_rejects_third_machine_mode_switches_after_multiplayer_coordination_was_prepared() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-third-machine-mode-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(155);
            let joybus_mode_bios = build_serial_mode_control_write_test_bios(0xC000);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&joybus_mode_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
            configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);

            let step_error = session.step(64).unwrap_err();
            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 switch serial mode from Multiplayer to JoyBus after multiplayer coordination was prepared but before the session owner advanced it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: 2,
                    device_id: 0,
                    send_data: 0x1111,
                    remaining_cycle_count: expected_cycle_count,
                    total_cycle_count: expected_cycle_count,
                })
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(2).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::JoyBus);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_fourth_machine_mode_switches_after_multiplayer_coordination_was_prepared() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-fourth-machine-mode-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(170);
            let joybus_mode_bios = build_serial_mode_control_write_test_bios(0xC000);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&joybus_mode_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
            configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
            configure_multiplayer_port(&mut session, 3, 0x4444, 0x2002);

            let step_error = session.step(64).unwrap_err();
            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 switch serial mode from Multiplayer to JoyBus after multiplayer coordination was prepared but before the session owner advanced it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: 3,
                    device_id: 0,
                    send_data: 0x1111,
                    remaining_cycle_count: expected_cycle_count,
                    total_cycle_count: expected_cycle_count,
                })
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(3).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(3).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::JoyBus);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_third_machine_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-third-machine-send-data-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(157);
            let mutated_send_data_bios = build_serial_multiplayer_send_data_write_test_bios(0x4444);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&mutated_send_data_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
            configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
            session.activate_secondary_multiplayer_transfer(1).unwrap();
            session.activate_secondary_multiplayer_transfer(2).unwrap();

            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(2).unwrap());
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

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine 2 mutate its prepared Multiplayer transfer from {:?} to {:?} before the session owner coordinated it",
                    expected_request, mutated_request
                )
            );
            assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), Some(mutated_request));
            assert_eq!(
                session
                    .machine(2)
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
fn step_rejects_fourth_machine_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-fourth-machine-send-data-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(171);
            let mutated_send_data_bios = build_serial_multiplayer_send_data_write_test_bios(0x5555);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&mutated_send_data_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
            configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
            configure_multiplayer_port(&mut session, 3, 0x4444, 0x2002);
            session.activate_secondary_multiplayer_transfer(1).unwrap();
            session.activate_secondary_multiplayer_transfer(2).unwrap();
            session.activate_secondary_multiplayer_transfer(3).unwrap();

            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(3).unwrap());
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

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine 3 mutate its prepared Multiplayer transfer from {:?} to {:?} before the session owner coordinated it",
                    expected_request, mutated_request
                )
            );
            assert_eq!(session.machine(3).unwrap().active_serial_transfer().unwrap(), Some(mutated_request));
            assert_eq!(
                session
                    .machine(3)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_send_data(),
                0x5555
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_third_machine_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-third-machine-clear-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(159);
            let cleared_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000)]);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&cleared_transfer_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
            configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
            session.activate_secondary_multiplayer_transfer(1).unwrap();
            session.activate_secondary_multiplayer_transfer(2).unwrap();

            let machine_1_expected_request = session
                .machine(1)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .unwrap();

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 clear its prepared Multiplayer transfer before the session owner coordinated it"
            );
            assert!(
                session
                    .machine(0)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap()
                    .is_some()
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), Some(machine_1_expected_request));
            assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(2).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Multiplayer);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_fourth_machine_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-fourth-machine-clear-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(172);
            let cleared_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000)]);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&cleared_transfer_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
            configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
            configure_multiplayer_port(&mut session, 3, 0x4444, 0x2002);
            session.activate_secondary_multiplayer_transfer(1).unwrap();
            session.activate_secondary_multiplayer_transfer(2).unwrap();
            session.activate_secondary_multiplayer_transfer(3).unwrap();

            let machine_1_expected_request = session
                .machine(1)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .unwrap();
            let machine_2_expected_request = session
                .machine(2)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .unwrap();

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 clear its prepared Multiplayer transfer before the session owner coordinated it"
            );
            assert!(
                session
                    .machine(0)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap()
                    .is_some()
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), Some(machine_1_expected_request));
            assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), Some(machine_2_expected_request));
            assert_eq!(session.machine(3).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(3).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Multiplayer);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_third_machine_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-third-machine-cycle-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(158);
            let reconfigured_timing_bios = build_serial_control_write_test_bios(0x2003);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&reconfigured_timing_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
            configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
            session.activate_secondary_multiplayer_transfer(1).unwrap();
            session.activate_secondary_multiplayer_transfer(2).unwrap();

            let expected_transfer_cycle_count = session
                .machine(2)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count()
                .unwrap();

            let step_error = session.step(64).unwrap_err();
            let mutated_transfer_cycle_count = session
                .machine(2)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count()
                .unwrap();

            assert_ne!(mutated_transfer_cycle_count, expected_transfer_cycle_count);
            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine 2 mutate its prepared Multiplayer transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner coordinated it"
                )
            );
            assert_eq!(
                active_multiplayer_cycle_count(session.machine(2).unwrap()),
                expected_transfer_cycle_count
            );
            assert_eq!(
                session
                    .machine(2)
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
fn step_rejects_fourth_machine_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-fourth-machine-cycle-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(173);
            let reconfigured_timing_bios = build_serial_control_write_test_bios(0x2003);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&reconfigured_timing_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
            configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
            configure_multiplayer_port(&mut session, 3, 0x4444, 0x2002);
            session.activate_secondary_multiplayer_transfer(1).unwrap();
            session.activate_secondary_multiplayer_transfer(2).unwrap();
            session.activate_secondary_multiplayer_transfer(3).unwrap();

            let expected_transfer_cycle_count = session
                .machine(3)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count()
                .unwrap();

            let step_error = session.step(64).unwrap_err();
            let mutated_transfer_cycle_count = session
                .machine(3)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count()
                .unwrap();

            assert_ne!(mutated_transfer_cycle_count, expected_transfer_cycle_count);
            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine 3 mutate its prepared Multiplayer transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner coordinated it"
                )
            );
            assert_eq!(
                active_multiplayer_cycle_count(session.machine(3).unwrap()),
                expected_transfer_cycle_count
            );
            assert_eq!(
                session
                    .machine(3)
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
fn step_rejects_third_machine_locally_restarted_prepared_multiplayer_transfer_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-third-machine-restart-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(160);
            let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000), (0x28, 0x2082)]);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&restarted_transfer_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
            configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
            session.activate_secondary_multiplayer_transfer(1).unwrap();
            session.activate_secondary_multiplayer_transfer(2).unwrap();

            let expected_request = session
                .machine(2)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .unwrap();
            let expected_transfer_generation = session
                .machine(2)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .active_transfer_generation()
                .unwrap();

            let step_error = session.step(64).unwrap_err();
            let restarted_serial_port_state = session.machine(2).unwrap().serial_port_state().unwrap();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 locally restart its prepared Multiplayer transfer before the session owner coordinated it"
            );
            assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), Some(expected_request));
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

#[test]
fn step_rejects_fourth_machine_locally_restarted_prepared_multiplayer_transfer_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-fourth-machine-restart-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(174);
            let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000), (0x28, 0x2082)]);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&restarted_transfer_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
            configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
            configure_multiplayer_port(&mut session, 3, 0x4444, 0x2002);
            session.activate_secondary_multiplayer_transfer(1).unwrap();
            session.activate_secondary_multiplayer_transfer(2).unwrap();
            session.activate_secondary_multiplayer_transfer(3).unwrap();

            let expected_request = session
                .machine(3)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .unwrap();
            let expected_transfer_generation = session
                .machine(3)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .active_transfer_generation()
                .unwrap();

            let step_error = session.step(64).unwrap_err();
            let restarted_serial_port_state = session.machine(3).unwrap().serial_port_state().unwrap();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 locally restart its prepared Multiplayer transfer before the session owner coordinated it"
            );
            assert_eq!(session.machine(3).unwrap().active_serial_transfer().unwrap(), Some(expected_request));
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

#[test]
fn step_rejects_guest_started_secondary_multiplayer_transfers_before_session_propagation() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-secondary-start-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(134);
            let bios_bytes = build_serial_control_write_test_bios(0x2082);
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
            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 1 locally start a Multiplayer transfer before the session owner propagated it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: 1,
                    device_id: 0,
                    send_data: 0x1111,
                    remaining_cycle_count: expected_cycle_count,
                    total_cycle_count: expected_cycle_count,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: 1,
                    device_id: 1,
                    send_data: 0x2222,
                    remaining_cycle_count: expected_cycle_count,
                    total_cycle_count: expected_cycle_count,
                })
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_fourth_machine_guest_started_multiplayer_transfer_before_session_propagation() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-fourth-machine-secondary-start-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(175);
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
            configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
            configure_multiplayer_port(&mut session, 3, 0x4444, 0x2002);

            let step_error = session.step(64).unwrap_err();
            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 locally start a Multiplayer transfer before the session owner propagated it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: 3,
                    device_id: 0,
                    send_data: 0x1111,
                    remaining_cycle_count: expected_cycle_count,
                    total_cycle_count: expected_cycle_count,
                })
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(
                session.machine(3).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: 3,
                    device_id: 3,
                    send_data: 0x4444,
                    remaining_cycle_count: expected_cycle_count,
                    total_cycle_count: expected_cycle_count,
                })
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_third_machine_guest_started_multiplayer_transfer_before_session_propagation() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-third-machine-secondary-start-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(156);
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
            configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);

            let step_error = session.step(64).unwrap_err();
            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 locally start a Multiplayer transfer before the session owner propagated it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: 2,
                    device_id: 0,
                    send_data: 0x1111,
                    remaining_cycle_count: expected_cycle_count,
                    total_cycle_count: expected_cycle_count,
                })
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: 2,
                    device_id: 2,
                    send_data: 0x3333,
                    remaining_cycle_count: expected_cycle_count,
                    total_cycle_count: expected_cycle_count,
                })
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
