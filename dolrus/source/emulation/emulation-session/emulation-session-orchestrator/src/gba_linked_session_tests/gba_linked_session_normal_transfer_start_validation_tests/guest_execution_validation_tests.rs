use super::super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_prepared_normal_8_send_data_mutated_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-guest-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(135);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_serial_normal_8_data_write_test_bios(0x44)),
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_branch_to_self_test_bios()),
                ],
            )
            .unwrap();

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 mutate its prepared Normal8 send data from 17 to 68 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x44,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .normal_8_data(),
                0x22
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_session_owner_prepared_normal_8_mode_switches_after_coordination_was_prepared() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-owner-mode-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(218);
            let joybus_mode_bios = build_serial_mode_control_write_test_bios(0xC000);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&joybus_mode_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 switch serial mode from Normal8 to JoyBus after Normal8 coordination was prepared but before the session owner completed it"
            );
            assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(session.machine(0).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::JoyBus);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_session_owner_prepared_normal_8_transfer_timing_reconfigured_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-owner-cycle-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(220);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_serial_control_write_test_bios(0x4080)),
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_branch_to_self_test_bios()),
                ],
            )
            .unwrap();

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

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
                    "gba linked session observed machine 0 mutate its prepared Normal8 transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
                )
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x11,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .configured_transfer_cycle_count(),
                Some(mutated_transfer_cycle_count)
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_session_owner_prepared_normal_8_transfer_cleared_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-owner-clear-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(221);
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

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 clear its prepared Normal8 transfer before the session owner completed it"
            );
            assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(session.machine(0).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Normal8);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_session_owner_locally_restarted_prepared_normal_8_transfer_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-owner-restart-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(222);
            let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x28, 0x4000), (0x28, 0x4082)]);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&restarted_transfer_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

            let step_error = session.step(64).unwrap_err();
            let restarted_serial_port_state = session.machine(0).unwrap().serial_port_state().unwrap();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 locally restart its prepared Normal8 transfer before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x11,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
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
fn step_rejects_fourth_machine_prepared_normal_8_send_data_mutated_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-fourth-machine-guest-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(185);
            let mutated_send_data_bios = build_serial_normal_8_data_write_test_bios(0x55);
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

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
            configure_normal_8_port(&mut session, 3, 0x44, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 mutate its prepared Normal8 send data from 68 to 85 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x11,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x33,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(3).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x55,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session
                    .machine(3)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .normal_8_data(),
                0x55
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_third_machine_prepared_normal_8_send_data_mutated_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-third-machine-guest-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(205);
            let mutated_send_data_bios = build_serial_normal_8_data_write_test_bios(0x44);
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

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            configure_normal_8_port(&mut session, 2, 0x33, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 mutate its prepared Normal8 send data from 51 to 68 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x11,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x44,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session
                    .machine(2)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .normal_8_data(),
                0x44
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_prepared_normal_8_mode_switches_after_coordination_was_prepared() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-mode-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(190);
            let joybus_mode_bios = build_serial_mode_control_write_test_bios(0xC000);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&joybus_mode_bios),
                ],
            )
            .unwrap();

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 1 switch serial mode from Normal8 to JoyBus after Normal8 coordination was prepared but before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x11,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(1).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::JoyBus);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_prepared_normal_8_transfer_cleared_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-clear-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(191);
            let cleared_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000)]);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&cleared_transfer_bios),
                ],
            )
            .unwrap();

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 1 clear its prepared Normal8 transfer before the session owner completed it"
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
            assert_eq!(session.machine(1).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Normal8);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_prepared_normal_8_locally_restarted_transfer_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-restart-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(192);
            let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x28, 0x4000), (0x28, 0x4082)]);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&restarted_transfer_bios),
                ],
            )
            .unwrap();

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

            let step_error = session.step(64).unwrap_err();
            let restarted_serial_port_state = session.machine(1).unwrap().serial_port_state().unwrap();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 1 locally restart its prepared Normal8 transfer before the session owner completed it"
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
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
fn step_rejects_third_machine_mode_switches_after_normal_8_coordination_was_prepared() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-third-machine-mode-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(206);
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

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            configure_normal_8_port(&mut session, 2, 0x33, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 switch serial mode from Normal8 to JoyBus after Normal8 coordination was prepared but before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x11,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(2).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::JoyBus);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_third_machine_prepared_normal_8_transfer_cleared_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-third-machine-clear-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(207);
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

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            configure_normal_8_port(&mut session, 2, 0x33, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 clear its prepared Normal8 transfer before the session owner completed it"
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
            assert_eq!(session.machine(2).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Normal8);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_third_machine_locally_restarted_prepared_normal_8_transfer_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-third-machine-restart-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(208);
            let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x28, 0x4000), (0x28, 0x4082)]);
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

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            configure_normal_8_port(&mut session, 2, 0x33, 0x4000);

            let step_error = session.step(64).unwrap_err();
            let restarted_serial_port_state = session.machine(2).unwrap().serial_port_state().unwrap();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 locally restart its prepared Normal8 transfer before the session owner completed it"
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x33,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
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
fn step_rejects_fourth_machine_mode_switches_after_normal_8_coordination_was_prepared() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-fourth-machine-mode-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(212);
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

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
            configure_normal_8_port(&mut session, 3, 0x44, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 switch serial mode from Normal8 to JoyBus after Normal8 coordination was prepared but before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x11,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x33,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(session.machine(3).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(3).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::JoyBus);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_fourth_machine_prepared_normal_8_transfer_cleared_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-fourth-machine-clear-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(213);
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

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
            configure_normal_8_port(&mut session, 3, 0x44, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 clear its prepared Normal8 transfer before the session owner completed it"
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
            assert_eq!(session.machine(3).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Normal8);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_prepared_normal_8_transfer_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-fourth-machine-restart-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(214);
            let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x28, 0x4000), (0x28, 0x4082)]);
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

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
            configure_normal_8_port(&mut session, 3, 0x44, 0x4000);

            let step_error = session.step(64).unwrap_err();
            let restarted_serial_port_state = session.machine(3).unwrap().serial_port_state().unwrap();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 locally restart its prepared Normal8 transfer before the session owner completed it"
            );
            assert_eq!(
                session.machine(3).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x44,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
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
fn step_rejects_prepared_normal_8_transfer_timing_reconfigured_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-cycle-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(209);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_branch_to_self_test_bios()),
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_serial_control_write_test_bios(0x4082)),
                ],
            )
            .unwrap();

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

            let expected_transfer_cycle_count = session
                .machine(1)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count()
                .unwrap();

            let step_error = session.step(64).unwrap_err();
            let mutated_transfer_cycle_count = session
                .machine(1)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count()
                .unwrap();

            assert_ne!(mutated_transfer_cycle_count, expected_transfer_cycle_count);
            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine 1 mutate its prepared Normal8 transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
                )
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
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
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_third_machine_prepared_normal_8_transfer_timing_reconfigured_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-third-machine-cycle-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(210);
            let reconfigured_timing_bios = build_serial_control_write_test_bios(0x4082);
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

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            configure_normal_8_port(&mut session, 2, 0x33, 0x4000);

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
                    "gba linked session observed machine 2 mutate its prepared Normal8 transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
                )
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x33,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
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
fn step_rejects_fourth_machine_prepared_normal_8_transfer_timing_reconfigured_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-fourth-machine-cycle-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(211);
            let reconfigured_timing_bios = build_serial_control_write_test_bios(0x4082);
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

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
            configure_normal_8_port(&mut session, 3, 0x44, 0x4000);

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
                    "gba linked session observed machine 3 mutate its prepared Normal8 transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
                )
            );
            assert_eq!(
                session.machine(3).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x44,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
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
fn step_rejects_session_owner_prepared_normal_32_send_data_mutated_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-owner-send-data-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(214);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_serial_normal_32_data_write_test_bios(0x99AA_BBCC)),
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_branch_to_self_test_bios()),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 mutate its prepared Normal32 send data from 287454020 to 2578103244 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x99AA_BBCC,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .normal_32_data(),
                0x5566_7788
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_session_owner_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-owner-cycle-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(215);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_serial_control_write_test_bios(0x5080)),
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_branch_to_self_test_bios()),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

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
                    "gba linked session observed machine 0 mutate its prepared Normal32 transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
                )
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .configured_transfer_cycle_count(),
                Some(mutated_transfer_cycle_count)
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_session_owner_prepared_normal_32_mode_switches_after_coordination_was_prepared() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-owner-mode-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(219);
            let joybus_mode_bios = build_serial_mode_control_write_test_bios(0xC000);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&joybus_mode_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 switch serial mode from Normal32 to JoyBus after Normal32 coordination was prepared but before the session owner completed it"
            );
            assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(session.machine(0).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::JoyBus);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_session_owner_prepared_normal_32_transfer_cleared_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-owner-clear-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(216);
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

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 clear its prepared Normal32 transfer before the session owner completed it"
            );
            assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(session.machine(0).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Normal32);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_session_owner_locally_restarted_prepared_normal_32_transfer_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-owner-restart-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(217);
            let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x28, 0x5000), (0x28, 0x5082)]);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&restarted_transfer_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

            let step_error = session.step(64).unwrap_err();
            let restarted_serial_port_state = session.machine(0).unwrap().serial_port_state().unwrap();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 locally restart its prepared Normal32 transfer before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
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
fn step_rejects_prepared_normal_32_send_data_mutated_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-send-data-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(212);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_branch_to_self_test_bios()),
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_serial_normal_32_data_write_test_bios(0x99AA_BBCC)),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 1 mutate its prepared Normal32 send data from 1432778632 to 2578103244 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x99AA_BBCC,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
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
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_third_machine_prepared_normal_32_send_data_mutated_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-third-machine-send-data-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(213);
            let mutated_send_data_bios = build_serial_normal_32_data_write_test_bios(0xDDEE_FF00);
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

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 mutate its prepared Normal32 send data from 2578103244 to 3723427584 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0xDDEE_FF00,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session
                    .machine(2)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .normal_32_data(),
                0xDDEE_FF00
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_fourth_machine_prepared_normal_32_send_data_mutated_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-fourth-machine-send-data-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(214);
            let mutated_send_data_bios = build_serial_normal_32_data_write_test_bios(0x1234_5678);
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

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
            configure_normal_32_port(&mut session, 3, 0xDDEE_FF00, 0x5000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 mutate its prepared Normal32 send data from 3723427584 to 305419896 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x99AA_BBCC,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(3).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1234_5678,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session
                    .machine(3)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .normal_32_data(),
                0x1234_5678
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-guest-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(136);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_branch_to_self_test_bios()),
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_serial_control_write_test_bios(0x5082)),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

            let step_error = session.step(256).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 1 mutate its prepared Normal32 transfer cycle count from 2048 to 256 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .configured_transfer_cycle_count(),
                Some(256)
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_third_machine_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-third-machine-guest-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(201);
            let reconfigured_timing_bios = build_serial_control_write_test_bios(0x5082);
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

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);

            let step_error = session.step(256).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 mutate its prepared Normal32 transfer cycle count from 2048 to 256 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x99AA_BBCC,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session
                    .machine(2)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .configured_transfer_cycle_count(),
                Some(256)
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_fourth_machine_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-fourth-machine-guest-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(186);
            let reconfigured_timing_bios = build_serial_control_write_test_bios(0x5082);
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

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
            configure_normal_32_port(&mut session, 3, 0xDDEE_FF00, 0x5000);

            let step_error = session.step(256).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 mutate its prepared Normal32 transfer cycle count from 2048 to 256 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x99AA_BBCC,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(3).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0xDDEE_FF00,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session
                    .machine(3)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .configured_transfer_cycle_count(),
                Some(256)
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_prepared_normal_32_mode_switches_after_coordination_was_prepared() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-mode-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(209);
            let joybus_mode_bios = build_serial_mode_control_write_test_bios(0xC000);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&joybus_mode_bios),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 1 switch serial mode from Normal32 to JoyBus after Normal32 coordination was prepared but before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(1).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::JoyBus);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_prepared_normal_32_transfer_cleared_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-clear-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(210);
            let cleared_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000)]);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&cleared_transfer_bios),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 1 clear its prepared Normal32 transfer before the session owner completed it"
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
            assert_eq!(session.machine(1).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Normal32);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_prepared_normal_32_locally_restarted_transfer_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-restart-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(211);
            let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x28, 0x5000), (0x28, 0x5082)]);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&restarted_transfer_bios),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

            let step_error = session.step(64).unwrap_err();
            let restarted_serial_port_state = session.machine(1).unwrap().serial_port_state().unwrap();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 1 locally restart its prepared Normal32 transfer before the session owner completed it"
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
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
fn step_rejects_third_machine_mode_switches_after_normal_32_coordination_was_prepared() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-third-machine-mode-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(202);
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

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 switch serial mode from Normal32 to JoyBus after Normal32 coordination was prepared but before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(2).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::JoyBus);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_fourth_machine_mode_switches_after_normal_32_coordination_was_prepared() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-fourth-machine-mode-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(187);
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

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
            configure_normal_32_port(&mut session, 3, 0xDDEE_FF00, 0x5000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 switch serial mode from Normal32 to JoyBus after Normal32 coordination was prepared but before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x99AA_BBCC,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(session.machine(3).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(3).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::JoyBus);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_third_machine_prepared_normal_32_transfer_cleared_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-third-machine-clear-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(203);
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

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 clear its prepared Normal32 transfer before the session owner completed it"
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
            assert_eq!(session.machine(2).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Normal32);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_fourth_machine_prepared_normal_32_transfer_cleared_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-fourth-machine-clear-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(188);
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

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
            configure_normal_32_port(&mut session, 3, 0xDDEE_FF00, 0x5000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 clear its prepared Normal32 transfer before the session owner completed it"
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
            assert_eq!(session.machine(3).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Normal32);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_third_machine_locally_restarted_prepared_normal_32_transfer_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-third-machine-restart-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(204);
            let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x28, 0x5000), (0x28, 0x5082)]);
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

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);

            let step_error = session.step(64).unwrap_err();
            let restarted_serial_port_state = session.machine(2).unwrap().serial_port_state().unwrap();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 2 locally restart its prepared Normal32 transfer before the session owner completed it"
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x99AA_BBCC,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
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
fn step_rejects_fourth_machine_locally_restarted_prepared_normal_32_transfer_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-fourth-machine-restart-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(189);
            let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x28, 0x5000), (0x28, 0x5082)]);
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

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
            configure_normal_32_port(&mut session, 3, 0xDDEE_FF00, 0x5000);

            let step_error = session.step(64).unwrap_err();
            let restarted_serial_port_state = session.machine(3).unwrap().serial_port_state().unwrap();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 locally restart its prepared Normal32 transfer before the session owner completed it"
            );
            assert_eq!(
                session.machine(3).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0xDDEE_FF00,
                    remaining_cycle_count: 192,
                    total_cycle_count: 256,
                })
            );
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
