use super::super::super::gba_linked_session_test_support::*;
use super::super::guest_execution_validation_test_matrix::*;
use super::guest_execution_validation_test_support::*;

generate_multiplayer_guest_execution_validation_tests! {
    step_rejects_second_machine_mode_switches_after_multiplayer_coordination_was_prepared => {
        runner: run_prepared_secondary_multiplayer_mode_switch_validation_test,
        thread_name: "emulation-session-multiplayer-second-machine-mode-mutation-test",
        session_id: SessionId(410),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_mode_switches_after_multiplayer_coordination_was_prepared_in_four_machine_sessions => {
        runner: run_prepared_secondary_multiplayer_mode_switch_validation_test,
        thread_name: "emulation-session-multiplayer-second-machine-four-machine-mode-mutation-test",
        session_id: SessionId(415),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_mode_switches_after_multiplayer_coordination_was_prepared => {
        runner: run_prepared_secondary_multiplayer_mode_switch_validation_test,
        thread_name: "emulation-session-multiplayer-third-machine-mode-mutation-test",
        session_id: SessionId(155),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_mode_switches_after_multiplayer_coordination_was_prepared => {
        runner: run_prepared_secondary_multiplayer_mode_switch_validation_test,
        thread_name: "emulation-session-multiplayer-fourth-machine-mode-mutation-test",
        session_id: SessionId(170),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 3,
    },
    step_rejects_second_machine_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination => {
        runner: run_prepared_secondary_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-multiplayer-second-machine-send-data-mutation-test",
        session_id: SessionId(411),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 1,
        extra_args: (THREE_MACHINE_MUTATED_SEND_DATA),
    },
    step_rejects_second_machine_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination_in_four_machine_sessions => {
        runner: run_prepared_secondary_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-multiplayer-second-machine-four-machine-send-data-mutation-test",
        session_id: SessionId(416),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 1,
        extra_args: (FOUR_MACHINE_MUTATED_SEND_DATA),
    },
    step_rejects_third_machine_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination => {
        runner: run_prepared_secondary_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-multiplayer-third-machine-send-data-mutation-test",
        session_id: SessionId(157),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 2,
        extra_args: (THREE_MACHINE_MUTATED_SEND_DATA),
    },
    step_rejects_fourth_machine_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination => {
        runner: run_prepared_secondary_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-multiplayer-fourth-machine-send-data-mutation-test",
        session_id: SessionId(171),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 3,
        extra_args: (FOUR_MACHINE_MUTATED_SEND_DATA),
    },
    step_rejects_second_machine_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination => {
        runner: run_prepared_secondary_multiplayer_transfer_cleared_validation_test,
        thread_name: "emulation-session-multiplayer-second-machine-clear-test",
        session_id: SessionId(412),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination_in_four_machine_sessions => {
        runner: run_prepared_secondary_multiplayer_transfer_cleared_validation_test,
        thread_name: "emulation-session-multiplayer-second-machine-four-machine-clear-test",
        session_id: SessionId(417),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination => {
        runner: run_prepared_secondary_multiplayer_transfer_cleared_validation_test,
        thread_name: "emulation-session-multiplayer-third-machine-clear-test",
        session_id: SessionId(159),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination => {
        runner: run_prepared_secondary_multiplayer_transfer_cleared_validation_test,
        thread_name: "emulation-session-multiplayer-fourth-machine-clear-test",
        session_id: SessionId(172),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 3,
    },
    step_rejects_second_machine_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination => {
        runner: run_prepared_secondary_multiplayer_transfer_timing_reconfigured_validation_test,
        thread_name: "emulation-session-multiplayer-second-machine-cycle-mutation-test",
        session_id: SessionId(413),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination_in_four_machine_sessions => {
        runner: run_prepared_secondary_multiplayer_transfer_timing_reconfigured_validation_test,
        thread_name: "emulation-session-multiplayer-second-machine-four-machine-cycle-mutation-test",
        session_id: SessionId(418),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination => {
        runner: run_prepared_secondary_multiplayer_transfer_timing_reconfigured_validation_test,
        thread_name: "emulation-session-multiplayer-third-machine-cycle-mutation-test",
        session_id: SessionId(158),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination => {
        runner: run_prepared_secondary_multiplayer_transfer_timing_reconfigured_validation_test,
        thread_name: "emulation-session-multiplayer-fourth-machine-cycle-mutation-test",
        session_id: SessionId(173),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 3,
    },
    step_rejects_second_machine_locally_restarted_prepared_multiplayer_transfer_before_coordination => {
        runner: run_prepared_secondary_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-multiplayer-second-machine-restart-test",
        session_id: SessionId(414),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_locally_restarted_prepared_multiplayer_transfer_before_coordination_in_four_machine_sessions => {
        runner: run_prepared_secondary_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-multiplayer-second-machine-four-machine-restart-test",
        session_id: SessionId(419),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_locally_restarted_prepared_multiplayer_transfer_before_coordination => {
        runner: run_prepared_secondary_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-multiplayer-third-machine-restart-test",
        session_id: SessionId(160),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_locally_restarted_prepared_multiplayer_transfer_before_coordination => {
        runner: run_prepared_secondary_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-multiplayer-fourth-machine-restart-test",
        session_id: SessionId(174),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 3,
    },
}

fn run_prepared_secondary_multiplayer_mode_switch_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    switched_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let joybus_mode_bios = build_serial_mode_control_write_test_bios(0xC000);
        let mut session = build_multiplayer_validation_session(session_id, &send_data_values, switched_machine_index, &joybus_mode_bios);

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
            assert_eq!(
                session
                    .machine(machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap(),
                None
            );

            let expected_mode = if machine_index == switched_machine_index {
                GbaSerialMode::JoyBus
            } else {
                GbaSerialMode::Multiplayer
            };
            assert_eq!(
                session
                    .machine(machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .mode(),
                expected_mode
            );
        }
    });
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

    run_guest_execution_validation_test(thread_name, move || {
        let mutated_send_data_bios = build_serial_multiplayer_send_data_write_test_bios(mutated_send_data);
        let mut session =
            build_prepared_secondary_multiplayer_validation_session(session_id, &send_data_values, mutated_machine_index, &mutated_send_data_bios);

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
    });
}

fn run_prepared_secondary_multiplayer_transfer_cleared_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    cleared_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let cleared_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000)]);
        let mut session = build_prepared_secondary_multiplayer_validation_session(session_id, &send_data_values, cleared_machine_index, &cleared_transfer_bios);
        let expected_secondary_requests = (1..send_data_values.len())
            .map(|machine_index| {
                session
                    .machine(machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap()
            })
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
            let active_transfer = session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap();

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
    });
}

fn run_prepared_secondary_multiplayer_transfer_timing_reconfigured_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    reconfigured_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let reconfigured_timing_bios = build_serial_control_write_test_bios(0x2003);
        let mut session =
            build_prepared_secondary_multiplayer_validation_session(session_id, &send_data_values, reconfigured_machine_index, &reconfigured_timing_bios);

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
    });
}

fn run_prepared_secondary_multiplayer_local_restart_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    restarted_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000), (0x28, 0x2082)]);
        let mut session =
            build_prepared_secondary_multiplayer_validation_session(session_id, &send_data_values, restarted_machine_index, &restarted_transfer_bios);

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
        let restarted_serial_port_state = session
            .machine(restarted_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap();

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
    });
}
