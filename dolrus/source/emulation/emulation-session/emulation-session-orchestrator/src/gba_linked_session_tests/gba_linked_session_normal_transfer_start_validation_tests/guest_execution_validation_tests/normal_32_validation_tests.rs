use super::super::super::gba_linked_session_test_support::*;
use super::super::guest_execution_validation_test_matrix::*;
use super::guest_execution_validation_test_support::*;

fn run_prepared_normal_32_send_data_mutation_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u32],
    mutated_machine_index: usize,
    mutated_send_data: u32,
) {
    let thread_name = thread_name.to_owned();
    let send_data_by_machine = send_data_by_machine.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let bios_images = build_bios_images_with_target_bios(
            send_data_by_machine.len(),
            mutated_machine_index,
            build_serial_normal_32_data_write_test_bios(mutated_send_data),
        );
        let load_requests = bios_images
            .iter()
            .map(|bios_image| GbaProgramLoadRequest::new().with_bios_bytes(bios_image))
            .collect::<Vec<_>>();
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        configure_prepared_normal_32_session_ports(&mut session, &send_data_by_machine);

        let step_error = session.step(64).unwrap_err();
        let mut expected_send_data_by_machine = send_data_by_machine.clone();
        expected_send_data_by_machine[mutated_machine_index] = mutated_send_data;

        assert_eq!(
            step_error.message(),
            format!(
                "gba linked session observed machine {mutated_machine_index} mutate its prepared Normal32 send data from {} to {mutated_send_data} before the session owner completed it",
                send_data_by_machine[mutated_machine_index]
            )
        );
        assert_prepared_normal_32_transfer_states(&session, &expected_send_data_by_machine, None);
        assert_eq!(
            session
                .machine(mutated_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .normal_32_data(),
            mutated_send_data
        );
    });
}

fn run_prepared_normal_32_mode_switch_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u32],
    switched_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_by_machine = send_data_by_machine.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let bios_images = build_bios_images_with_target_bios(
            send_data_by_machine.len(),
            switched_machine_index,
            build_serial_mode_control_write_test_bios(0xC000),
        );
        let load_requests = bios_images
            .iter()
            .map(|bios_image| GbaProgramLoadRequest::new().with_bios_bytes(bios_image))
            .collect::<Vec<_>>();
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        configure_prepared_normal_32_session_ports(&mut session, &send_data_by_machine);

        let step_error = session.step(64).unwrap_err();

        assert_eq!(
            step_error.message(),
            format!(
                "gba linked session observed machine {switched_machine_index} switch serial mode from Normal32 to JoyBus after Normal32 coordination was prepared but before the session owner completed it"
            )
        );
        assert_prepared_normal_32_transfer_states(&session, &send_data_by_machine, Some(switched_machine_index));
        assert_eq!(
            session
                .machine(switched_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .mode(),
            GbaSerialMode::JoyBus
        );
    });
}

fn run_prepared_normal_32_clear_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u32],
    cleared_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_by_machine = send_data_by_machine.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let bios_images = build_bios_images_with_target_bios(
            send_data_by_machine.len(),
            cleared_machine_index,
            build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000)]),
        );
        let load_requests = bios_images
            .iter()
            .map(|bios_image| GbaProgramLoadRequest::new().with_bios_bytes(bios_image))
            .collect::<Vec<_>>();
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        configure_prepared_normal_32_session_ports(&mut session, &send_data_by_machine);

        let step_error = session.step(64).unwrap_err();

        assert_eq!(
            step_error.message(),
            format!("gba linked session observed machine {cleared_machine_index} clear its prepared Normal32 transfer before the session owner completed it")
        );
        assert_prepared_normal_32_transfer_states(&session, &send_data_by_machine, Some(cleared_machine_index));
        assert_eq!(
            session
                .machine(cleared_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .mode(),
            GbaSerialMode::Normal32
        );
    });
}

fn run_prepared_normal_32_local_restart_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u32],
    restarted_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_by_machine = send_data_by_machine.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let bios_images = build_bios_images_with_target_bios(
            send_data_by_machine.len(),
            restarted_machine_index,
            build_serial_register_write_sequence_test_bios(&[(0x28, 0x5000), (0x28, 0x5082)]),
        );
        let load_requests = bios_images
            .iter()
            .map(|bios_image| GbaProgramLoadRequest::new().with_bios_bytes(bios_image))
            .collect::<Vec<_>>();
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        configure_prepared_normal_32_session_ports(&mut session, &send_data_by_machine);

        let step_error = session.step(64).unwrap_err();
        let restarted_serial_port_state = session
            .machine(restarted_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap();

        assert_eq!(
            step_error.message(),
            format!(
                "gba linked session observed machine {restarted_machine_index} locally restart its prepared Normal32 transfer before the session owner completed it"
            )
        );
        assert_prepared_normal_32_transfer_states(&session, &send_data_by_machine, None);
        assert!(
            restarted_serial_port_state
                .active_transfer_generation()
                .is_some()
        );
    });
}

fn run_prepared_normal_32_cycle_count_mutation_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u32],
    reconfigured_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_by_machine = send_data_by_machine.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let bios_images = build_bios_images_with_target_bios(
            send_data_by_machine.len(),
            reconfigured_machine_index,
            build_serial_control_write_test_bios(0x5082),
        );
        let load_requests = bios_images
            .iter()
            .map(|bios_image| GbaProgramLoadRequest::new().with_bios_bytes(bios_image))
            .collect::<Vec<_>>();
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        configure_prepared_normal_32_session_ports(&mut session, &send_data_by_machine);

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
                "gba linked session observed machine {reconfigured_machine_index} mutate its prepared Normal32 transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
            )
        );
        assert_prepared_normal_32_transfer_states(&session, &send_data_by_machine, None);
        assert_eq!(
            session
                .machine(reconfigured_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count(),
            Some(mutated_transfer_cycle_count)
        );
    });
}

fn run_prepared_normal_32_completion_edge_cycle_count_mutation_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u32],
    reconfigured_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_by_machine = send_data_by_machine.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let bios_images = build_bios_images_with_target_bios(
            send_data_by_machine.len(),
            reconfigured_machine_index,
            build_serial_control_write_test_bios(0x5082),
        );
        let load_requests = bios_images
            .iter()
            .map(|bios_image| GbaProgramLoadRequest::new().with_bios_bytes(bios_image))
            .collect::<Vec<_>>();
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        configure_prepared_normal_32_session_ports(&mut session, &send_data_by_machine);

        let expected_transfer_cycle_count = session
            .machine(reconfigured_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count()
            .unwrap();

        let step_error = session.step(256).unwrap_err();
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
                "gba linked session observed machine {reconfigured_machine_index} mutate its prepared Normal32 transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
            )
        );
        assert_completed_normal_32_transfer_states(&session, &send_data_by_machine);
        assert_eq!(
            session
                .machine(reconfigured_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count(),
            Some(mutated_transfer_cycle_count)
        );
    });
}

fn run_session_owner_prepared_normal_32_cycle_count_mutation_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u32],
    reconfigured_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_by_machine = send_data_by_machine.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let bios_images = build_bios_images_with_target_bios(
            send_data_by_machine.len(),
            reconfigured_machine_index,
            build_serial_control_write_test_bios(0x5080),
        );
        let load_requests = bios_images
            .iter()
            .map(|bios_image| GbaProgramLoadRequest::new().with_bios_bytes(bios_image))
            .collect::<Vec<_>>();
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        configure_prepared_normal_32_session_ports(&mut session, &send_data_by_machine);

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
                "gba linked session observed machine {reconfigured_machine_index} mutate its prepared Normal32 transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
            )
        );
        assert_prepared_normal_32_transfer_states(&session, &send_data_by_machine, None);
        assert_eq!(
            session
                .machine(reconfigured_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .configured_transfer_cycle_count(),
            Some(mutated_transfer_cycle_count)
        );
    });
}

generate_prepared_normal_guest_execution_validation_tests! {
    step_rejects_session_owner_prepared_normal_32_send_data_mutated_by_guest_execution_before_completion => {
        runner: run_prepared_normal_32_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-32-owner-send-data-mutation-test",
        session_id: SessionId(214),
        send_data_values: &TWO_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
        extra_args: (0x99AA_BBCC),
    },
    step_rejects_session_owner_prepared_normal_32_send_data_mutated_by_guest_execution_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_32_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-32-owner-three-machine-send-data-mutation-test",
        session_id: SessionId(591),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
        extra_args: (0xDDEE_FF00),
    },
    step_rejects_session_owner_prepared_normal_32_send_data_mutated_by_guest_execution_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_32_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-32-owner-four-machine-send-data-mutation-test",
        session_id: SessionId(592),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
        extra_args: (0x1234_5678),
    },
    step_rejects_session_owner_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion => {
        runner: run_session_owner_prepared_normal_32_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-32-owner-cycle-mutation-test",
        session_id: SessionId(215),
        send_data_values: &TWO_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion_in_three_machine_sessions => {
        runner: run_session_owner_prepared_normal_32_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-32-owner-three-machine-cycle-mutation-test",
        session_id: SessionId(593),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion_in_four_machine_sessions => {
        runner: run_session_owner_prepared_normal_32_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-32-owner-four-machine-cycle-mutation-test",
        session_id: SessionId(594),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_32_mode_switches_after_coordination_was_prepared => {
        runner: run_prepared_normal_32_mode_switch_validation_test,
        thread_name: "emulation-session-normal-32-owner-mode-mutation-test",
        session_id: SessionId(219),
        send_data_values: &TWO_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_32_mode_switches_after_coordination_was_prepared_in_three_machine_sessions => {
        runner: run_prepared_normal_32_mode_switch_validation_test,
        thread_name: "emulation-session-normal-32-owner-three-machine-mode-mutation-test",
        session_id: SessionId(595),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_32_mode_switches_after_coordination_was_prepared_in_four_machine_sessions => {
        runner: run_prepared_normal_32_mode_switch_validation_test,
        thread_name: "emulation-session-normal-32-owner-four-machine-mode-mutation-test",
        session_id: SessionId(596),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_32_transfer_cleared_by_guest_execution_before_completion => {
        runner: run_prepared_normal_32_clear_validation_test,
        thread_name: "emulation-session-normal-32-owner-clear-test",
        session_id: SessionId(216),
        send_data_values: &TWO_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_32_transfer_cleared_by_guest_execution_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_32_clear_validation_test,
        thread_name: "emulation-session-normal-32-owner-three-machine-clear-test",
        session_id: SessionId(597),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_32_transfer_cleared_by_guest_execution_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_32_clear_validation_test,
        thread_name: "emulation-session-normal-32-owner-four-machine-clear-test",
        session_id: SessionId(598),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_locally_restarted_prepared_normal_32_transfer_before_completion => {
        runner: run_prepared_normal_32_local_restart_validation_test,
        thread_name: "emulation-session-normal-32-owner-restart-test",
        session_id: SessionId(217),
        send_data_values: &TWO_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_locally_restarted_prepared_normal_32_transfer_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_32_local_restart_validation_test,
        thread_name: "emulation-session-normal-32-owner-three-machine-restart-test",
        session_id: SessionId(599),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_locally_restarted_prepared_normal_32_transfer_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_32_local_restart_validation_test,
        thread_name: "emulation-session-normal-32-owner-four-machine-restart-test",
        session_id: SessionId(600),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_prepared_normal_32_send_data_mutated_by_guest_execution_before_completion => {
        runner: run_prepared_normal_32_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-32-send-data-mutation-test",
        session_id: SessionId(212),
        send_data_values: &TWO_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
        extra_args: (0x99AA_BBCC),
    },
    step_rejects_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion => {
        runner: run_prepared_normal_32_completion_edge_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-32-guest-mutation-test",
        session_id: SessionId(136),
        send_data_values: &TWO_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_prepared_normal_32_mode_switches_after_coordination_was_prepared => {
        runner: run_prepared_normal_32_mode_switch_validation_test,
        thread_name: "emulation-session-normal-32-mode-mutation-test",
        session_id: SessionId(209),
        send_data_values: &TWO_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_prepared_normal_32_transfer_cleared_by_guest_execution_before_completion => {
        runner: run_prepared_normal_32_clear_validation_test,
        thread_name: "emulation-session-normal-32-clear-test",
        session_id: SessionId(210),
        send_data_values: &TWO_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_prepared_normal_32_locally_restarted_transfer_before_completion => {
        runner: run_prepared_normal_32_local_restart_validation_test,
        thread_name: "emulation-session-normal-32-restart-test",
        session_id: SessionId(211),
        send_data_values: &TWO_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_prepared_normal_32_send_data_mutated_by_guest_execution_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_32_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-32-second-machine-three-machine-send-data-mutation-test",
        session_id: SessionId(463),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
        extra_args: (0x1234_5678),
    },
    step_rejects_second_machine_prepared_normal_32_send_data_mutated_by_guest_execution_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_32_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-32-second-machine-four-machine-send-data-mutation-test",
        session_id: SessionId(464),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
        extra_args: (0x1234_5678),
    },
    step_rejects_third_machine_prepared_normal_32_send_data_mutated_by_guest_execution_before_completion => {
        runner: run_prepared_normal_32_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-32-third-machine-send-data-mutation-test",
        session_id: SessionId(213),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 2,
        extra_args: (0xDDEE_FF00),
    },
    step_rejects_fourth_machine_prepared_normal_32_send_data_mutated_by_guest_execution_before_completion => {
        runner: run_prepared_normal_32_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-32-fourth-machine-send-data-mutation-test",
        session_id: SessionId(214),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 3,
        extra_args: (0x1234_5678),
    },
    step_rejects_second_machine_mode_switches_after_normal_32_coordination_was_prepared_in_three_machine_sessions => {
        runner: run_prepared_normal_32_mode_switch_validation_test,
        thread_name: "emulation-session-normal-32-second-machine-three-machine-mode-mutation-test",
        session_id: SessionId(465),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_mode_switches_after_normal_32_coordination_was_prepared_in_four_machine_sessions => {
        runner: run_prepared_normal_32_mode_switch_validation_test,
        thread_name: "emulation-session-normal-32-second-machine-four-machine-mode-mutation-test",
        session_id: SessionId(466),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_mode_switches_after_normal_32_coordination_was_prepared => {
        runner: run_prepared_normal_32_mode_switch_validation_test,
        thread_name: "emulation-session-normal-32-third-machine-mode-mutation-test",
        session_id: SessionId(202),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_mode_switches_after_normal_32_coordination_was_prepared => {
        runner: run_prepared_normal_32_mode_switch_validation_test,
        thread_name: "emulation-session-normal-32-fourth-machine-mode-mutation-test",
        session_id: SessionId(187),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 3,
    },
    step_rejects_second_machine_prepared_normal_32_transfer_cleared_by_guest_execution_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_32_clear_validation_test,
        thread_name: "emulation-session-normal-32-second-machine-three-machine-clear-test",
        session_id: SessionId(467),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_prepared_normal_32_transfer_cleared_by_guest_execution_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_32_clear_validation_test,
        thread_name: "emulation-session-normal-32-second-machine-four-machine-clear-test",
        session_id: SessionId(468),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_prepared_normal_32_transfer_cleared_by_guest_execution_before_completion => {
        runner: run_prepared_normal_32_clear_validation_test,
        thread_name: "emulation-session-normal-32-third-machine-clear-test",
        session_id: SessionId(203),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_prepared_normal_32_transfer_cleared_by_guest_execution_before_completion => {
        runner: run_prepared_normal_32_clear_validation_test,
        thread_name: "emulation-session-normal-32-fourth-machine-clear-test",
        session_id: SessionId(188),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 3,
    },
    step_rejects_second_machine_locally_restarted_prepared_normal_32_transfer_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_32_local_restart_validation_test,
        thread_name: "emulation-session-normal-32-second-machine-three-machine-restart-test",
        session_id: SessionId(469),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_locally_restarted_prepared_normal_32_transfer_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_32_local_restart_validation_test,
        thread_name: "emulation-session-normal-32-second-machine-four-machine-restart-test",
        session_id: SessionId(470),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_locally_restarted_prepared_normal_32_transfer_before_completion => {
        runner: run_prepared_normal_32_local_restart_validation_test,
        thread_name: "emulation-session-normal-32-third-machine-restart-test",
        session_id: SessionId(204),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_locally_restarted_prepared_normal_32_transfer_before_completion => {
        runner: run_prepared_normal_32_local_restart_validation_test,
        thread_name: "emulation-session-normal-32-fourth-machine-restart-test",
        session_id: SessionId(189),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 3,
    },
    step_rejects_second_machine_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_32_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-32-second-machine-three-machine-cycle-mutation-test",
        session_id: SessionId(471),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_32_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-32-second-machine-four-machine-cycle-mutation-test",
        session_id: SessionId(472),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion => {
        runner: run_prepared_normal_32_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-32-third-machine-guest-mutation-test",
        session_id: SessionId(201),
        send_data_values: &THREE_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion => {
        runner: run_prepared_normal_32_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-32-fourth-machine-guest-mutation-test",
        session_id: SessionId(186),
        send_data_values: &FOUR_MACHINE_NORMAL_32_SEND_DATA,
        machine_index: 3,
    },
}
