use super::super::super::gba_linked_session_test_support::*;
use super::super::guest_execution_validation_test_matrix::*;
use super::guest_execution_validation_test_support::*;

fn run_prepared_normal_8_send_data_mutation_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u8],
    mutated_machine_index: usize,
    mutated_send_data: u8,
) {
    let thread_name = thread_name.to_owned();
    let send_data_by_machine = send_data_by_machine.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let bios_images = build_bios_images_with_target_bios(
            send_data_by_machine.len(),
            mutated_machine_index,
            build_serial_normal_8_data_write_test_bios(mutated_send_data),
        );
        let load_requests = bios_images
            .iter()
            .map(|bios_image| GbaProgramLoadRequest::new().with_bios_bytes(bios_image))
            .collect::<Vec<_>>();
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        configure_prepared_normal_8_session_ports(&mut session, &send_data_by_machine);

        let step_error = session.step(64).unwrap_err();
        let mut expected_send_data_by_machine = send_data_by_machine.clone();
        expected_send_data_by_machine[mutated_machine_index] = mutated_send_data;

        assert_eq!(
            step_error.message(),
            format!(
                "gba linked session observed machine {mutated_machine_index} mutate its prepared Normal8 send data from {} to {mutated_send_data} before the session owner completed it",
                send_data_by_machine[mutated_machine_index]
            )
        );
        assert_prepared_normal_8_transfer_states(&session, &expected_send_data_by_machine, None);
        assert_eq!(
            session
                .machine(mutated_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .normal_8_data(),
            mutated_send_data
        );
    });
}

fn run_prepared_normal_8_mode_switch_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u8],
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

        configure_prepared_normal_8_session_ports(&mut session, &send_data_by_machine);

        let step_error = session.step(64).unwrap_err();

        assert_eq!(
            step_error.message(),
            format!(
                "gba linked session observed machine {switched_machine_index} switch serial mode from Normal8 to JoyBus after Normal8 coordination was prepared but before the session owner completed it"
            )
        );
        assert_prepared_normal_8_transfer_states(&session, &send_data_by_machine, Some(switched_machine_index));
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

fn run_prepared_normal_8_clear_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u8],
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

        configure_prepared_normal_8_session_ports(&mut session, &send_data_by_machine);

        let step_error = session.step(64).unwrap_err();

        assert_eq!(
            step_error.message(),
            format!("gba linked session observed machine {cleared_machine_index} clear its prepared Normal8 transfer before the session owner completed it")
        );
        assert_prepared_normal_8_transfer_states(&session, &send_data_by_machine, Some(cleared_machine_index));
        assert_eq!(
            session
                .machine(cleared_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .mode(),
            GbaSerialMode::Normal8
        );
    });
}

fn run_prepared_normal_8_local_restart_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u8],
    restarted_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_by_machine = send_data_by_machine.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let bios_images = build_bios_images_with_target_bios(
            send_data_by_machine.len(),
            restarted_machine_index,
            build_serial_register_write_sequence_test_bios(&[(0x28, 0x4000), (0x28, 0x4082)]),
        );
        let load_requests = bios_images
            .iter()
            .map(|bios_image| GbaProgramLoadRequest::new().with_bios_bytes(bios_image))
            .collect::<Vec<_>>();
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        configure_prepared_normal_8_session_ports(&mut session, &send_data_by_machine);

        let step_error = session.step(64).unwrap_err();
        let restarted_serial_port_state = session
            .machine(restarted_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap();

        assert_eq!(
            step_error.message(),
            format!(
                "gba linked session observed machine {restarted_machine_index} locally restart its prepared Normal8 transfer before the session owner completed it"
            )
        );
        assert_prepared_normal_8_transfer_states(&session, &send_data_by_machine, None);
        assert!(
            restarted_serial_port_state
                .active_transfer_generation()
                .is_some()
        );
    });
}

fn run_prepared_normal_8_cycle_count_mutation_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u8],
    reconfigured_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_by_machine = send_data_by_machine.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let bios_images = build_bios_images_with_target_bios(
            send_data_by_machine.len(),
            reconfigured_machine_index,
            build_serial_control_write_test_bios(0x4082),
        );
        let load_requests = bios_images
            .iter()
            .map(|bios_image| GbaProgramLoadRequest::new().with_bios_bytes(bios_image))
            .collect::<Vec<_>>();
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        configure_prepared_normal_8_session_ports(&mut session, &send_data_by_machine);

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
                "gba linked session observed machine {reconfigured_machine_index} mutate its prepared Normal8 transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
            )
        );
        assert_prepared_normal_8_transfer_states(&session, &send_data_by_machine, None);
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

fn run_session_owner_prepared_normal_8_cycle_count_mutation_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u8],
    reconfigured_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_by_machine = send_data_by_machine.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let bios_images = build_bios_images_with_target_bios(
            send_data_by_machine.len(),
            reconfigured_machine_index,
            build_serial_control_write_test_bios(0x4080),
        );
        let load_requests = bios_images
            .iter()
            .map(|bios_image| GbaProgramLoadRequest::new().with_bios_bytes(bios_image))
            .collect::<Vec<_>>();
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        configure_prepared_normal_8_session_ports(&mut session, &send_data_by_machine);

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
                "gba linked session observed machine {reconfigured_machine_index} mutate its prepared Normal8 transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
            )
        );
        assert_prepared_normal_8_transfer_states(&session, &send_data_by_machine, None);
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
    step_rejects_prepared_normal_8_send_data_mutated_by_guest_execution_before_completion => {
        runner: run_prepared_normal_8_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-8-guest-mutation-test",
        session_id: SessionId(135),
        send_data_values: &TWO_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
        extra_args: (0x44),
    },
    step_rejects_session_owner_prepared_normal_8_send_data_mutated_by_guest_execution_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_8_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-8-owner-three-machine-send-data-mutation-test",
        session_id: SessionId(581),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
        extra_args: (0x44),
    },
    step_rejects_session_owner_prepared_normal_8_send_data_mutated_by_guest_execution_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_8_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-8-owner-four-machine-send-data-mutation-test",
        session_id: SessionId(582),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
        extra_args: (0x55),
    },
    step_rejects_session_owner_prepared_normal_8_mode_switches_after_coordination_was_prepared => {
        runner: run_prepared_normal_8_mode_switch_validation_test,
        thread_name: "emulation-session-normal-8-owner-mode-mutation-test",
        session_id: SessionId(218),
        send_data_values: &TWO_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_8_mode_switches_after_coordination_was_prepared_in_three_machine_sessions => {
        runner: run_prepared_normal_8_mode_switch_validation_test,
        thread_name: "emulation-session-normal-8-owner-three-machine-mode-mutation-test",
        session_id: SessionId(583),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_8_mode_switches_after_coordination_was_prepared_in_four_machine_sessions => {
        runner: run_prepared_normal_8_mode_switch_validation_test,
        thread_name: "emulation-session-normal-8-owner-four-machine-mode-mutation-test",
        session_id: SessionId(584),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_8_transfer_timing_reconfigured_by_guest_execution_before_completion => {
        runner: run_session_owner_prepared_normal_8_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-8-owner-cycle-mutation-test",
        session_id: SessionId(220),
        send_data_values: &TWO_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_8_transfer_timing_reconfigured_by_guest_execution_before_completion_in_three_machine_sessions => {
        runner: run_session_owner_prepared_normal_8_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-8-owner-three-machine-cycle-mutation-test",
        session_id: SessionId(585),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_8_transfer_timing_reconfigured_by_guest_execution_before_completion_in_four_machine_sessions => {
        runner: run_session_owner_prepared_normal_8_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-8-owner-four-machine-cycle-mutation-test",
        session_id: SessionId(586),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_8_transfer_cleared_by_guest_execution_before_completion => {
        runner: run_prepared_normal_8_clear_validation_test,
        thread_name: "emulation-session-normal-8-owner-clear-test",
        session_id: SessionId(221),
        send_data_values: &TWO_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_8_transfer_cleared_by_guest_execution_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_8_clear_validation_test,
        thread_name: "emulation-session-normal-8-owner-three-machine-clear-test",
        session_id: SessionId(587),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_normal_8_transfer_cleared_by_guest_execution_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_8_clear_validation_test,
        thread_name: "emulation-session-normal-8-owner-four-machine-clear-test",
        session_id: SessionId(588),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_locally_restarted_prepared_normal_8_transfer_before_completion => {
        runner: run_prepared_normal_8_local_restart_validation_test,
        thread_name: "emulation-session-normal-8-owner-restart-test",
        session_id: SessionId(222),
        send_data_values: &TWO_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_locally_restarted_prepared_normal_8_transfer_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_8_local_restart_validation_test,
        thread_name: "emulation-session-normal-8-owner-three-machine-restart-test",
        session_id: SessionId(589),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_locally_restarted_prepared_normal_8_transfer_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_8_local_restart_validation_test,
        thread_name: "emulation-session-normal-8-owner-four-machine-restart-test",
        session_id: SessionId(590),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_prepared_normal_8_mode_switches_after_coordination_was_prepared => {
        runner: run_prepared_normal_8_mode_switch_validation_test,
        thread_name: "emulation-session-normal-8-mode-mutation-test",
        session_id: SessionId(190),
        send_data_values: &TWO_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_prepared_normal_8_transfer_cleared_by_guest_execution_before_completion => {
        runner: run_prepared_normal_8_clear_validation_test,
        thread_name: "emulation-session-normal-8-clear-test",
        session_id: SessionId(191),
        send_data_values: &TWO_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_prepared_normal_8_locally_restarted_transfer_before_completion => {
        runner: run_prepared_normal_8_local_restart_validation_test,
        thread_name: "emulation-session-normal-8-restart-test",
        session_id: SessionId(192),
        send_data_values: &TWO_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_prepared_normal_8_transfer_timing_reconfigured_by_guest_execution_before_completion => {
        runner: run_prepared_normal_8_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-8-cycle-mutation-test",
        session_id: SessionId(209),
        send_data_values: &TWO_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_prepared_normal_8_send_data_mutated_by_guest_execution_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_8_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-8-second-machine-three-machine-send-data-mutation-test",
        session_id: SessionId(453),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
        extra_args: (0x44),
    },
    step_rejects_second_machine_prepared_normal_8_send_data_mutated_by_guest_execution_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_8_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-8-second-machine-four-machine-send-data-mutation-test",
        session_id: SessionId(454),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
        extra_args: (0x55),
    },
    step_rejects_third_machine_prepared_normal_8_send_data_mutated_by_guest_execution_before_completion => {
        runner: run_prepared_normal_8_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-8-third-machine-guest-mutation-test",
        session_id: SessionId(205),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 2,
        extra_args: (0x44),
    },
    step_rejects_fourth_machine_prepared_normal_8_send_data_mutated_by_guest_execution_before_completion => {
        runner: run_prepared_normal_8_send_data_mutation_validation_test,
        thread_name: "emulation-session-normal-8-fourth-machine-guest-mutation-test",
        session_id: SessionId(185),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 3,
        extra_args: (0x55),
    },
    step_rejects_second_machine_mode_switches_after_normal_8_coordination_was_prepared_in_three_machine_sessions => {
        runner: run_prepared_normal_8_mode_switch_validation_test,
        thread_name: "emulation-session-normal-8-second-machine-three-machine-mode-mutation-test",
        session_id: SessionId(455),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_mode_switches_after_normal_8_coordination_was_prepared_in_four_machine_sessions => {
        runner: run_prepared_normal_8_mode_switch_validation_test,
        thread_name: "emulation-session-normal-8-second-machine-four-machine-mode-mutation-test",
        session_id: SessionId(456),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_mode_switches_after_normal_8_coordination_was_prepared => {
        runner: run_prepared_normal_8_mode_switch_validation_test,
        thread_name: "emulation-session-normal-8-third-machine-mode-mutation-test",
        session_id: SessionId(206),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_mode_switches_after_normal_8_coordination_was_prepared => {
        runner: run_prepared_normal_8_mode_switch_validation_test,
        thread_name: "emulation-session-normal-8-fourth-machine-mode-mutation-test",
        session_id: SessionId(212),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 3,
    },
    step_rejects_second_machine_prepared_normal_8_transfer_cleared_by_guest_execution_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_8_clear_validation_test,
        thread_name: "emulation-session-normal-8-second-machine-three-machine-clear-test",
        session_id: SessionId(457),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_prepared_normal_8_transfer_cleared_by_guest_execution_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_8_clear_validation_test,
        thread_name: "emulation-session-normal-8-second-machine-four-machine-clear-test",
        session_id: SessionId(458),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_prepared_normal_8_transfer_cleared_by_guest_execution_before_completion => {
        runner: run_prepared_normal_8_clear_validation_test,
        thread_name: "emulation-session-normal-8-third-machine-clear-test",
        session_id: SessionId(207),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_prepared_normal_8_transfer_cleared_by_guest_execution_before_completion => {
        runner: run_prepared_normal_8_clear_validation_test,
        thread_name: "emulation-session-normal-8-fourth-machine-clear-test",
        session_id: SessionId(213),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 3,
    },
    step_rejects_second_machine_locally_restarted_prepared_normal_8_transfer_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_8_local_restart_validation_test,
        thread_name: "emulation-session-normal-8-second-machine-three-machine-restart-test",
        session_id: SessionId(459),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_locally_restarted_prepared_normal_8_transfer_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_8_local_restart_validation_test,
        thread_name: "emulation-session-normal-8-second-machine-four-machine-restart-test",
        session_id: SessionId(460),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_locally_restarted_prepared_normal_8_transfer_before_completion => {
        runner: run_prepared_normal_8_local_restart_validation_test,
        thread_name: "emulation-session-normal-8-third-machine-restart-test",
        session_id: SessionId(208),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_locally_restarted_prepared_normal_8_transfer_before_completion => {
        runner: run_prepared_normal_8_local_restart_validation_test,
        thread_name: "emulation-session-normal-8-fourth-machine-restart-test",
        session_id: SessionId(214),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 3,
    },
    step_rejects_second_machine_prepared_normal_8_transfer_timing_reconfigured_by_guest_execution_before_completion_in_three_machine_sessions => {
        runner: run_prepared_normal_8_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-8-second-machine-three-machine-cycle-mutation-test",
        session_id: SessionId(461),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_prepared_normal_8_transfer_timing_reconfigured_by_guest_execution_before_completion_in_four_machine_sessions => {
        runner: run_prepared_normal_8_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-8-second-machine-four-machine-cycle-mutation-test",
        session_id: SessionId(462),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_prepared_normal_8_transfer_timing_reconfigured_by_guest_execution_before_completion => {
        runner: run_prepared_normal_8_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-8-third-machine-cycle-mutation-test",
        session_id: SessionId(210),
        send_data_values: &THREE_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_prepared_normal_8_transfer_timing_reconfigured_by_guest_execution_before_completion => {
        runner: run_prepared_normal_8_cycle_count_mutation_validation_test,
        thread_name: "emulation-session-normal-8-fourth-machine-cycle-mutation-test",
        session_id: SessionId(211),
        send_data_values: &FOUR_MACHINE_NORMAL_8_SEND_DATA,
        machine_index: 3,
    },
}
