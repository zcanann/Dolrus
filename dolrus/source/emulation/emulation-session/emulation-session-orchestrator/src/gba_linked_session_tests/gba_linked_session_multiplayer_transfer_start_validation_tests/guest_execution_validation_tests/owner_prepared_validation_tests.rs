use super::super::super::gba_linked_session_test_support::*;
use super::super::guest_execution_validation_test_matrix::*;
use super::guest_execution_validation_test_support::*;

generate_multiplayer_guest_execution_validation_tests! {
    step_rejects_session_owner_prepared_multiplayer_mode_switches_after_coordination_was_prepared => {
        runner: run_prepared_owner_multiplayer_mode_switch_validation_test,
        thread_name: "emulation-session-multiplayer-mode-mutation-test",
        session_id: SessionId(133),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination => {
        runner: run_prepared_owner_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-multiplayer-owner-send-data-mutation-test",
        session_id: SessionId(223),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        machine_index: 0,
        extra_args: (TWO_MACHINE_MUTATED_SEND_DATA),
    },
    step_rejects_session_owner_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination => {
        runner: run_prepared_owner_multiplayer_transfer_timing_reconfigured_validation_test,
        thread_name: "emulation-session-multiplayer-owner-cycle-mutation-test",
        session_id: SessionId(224),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination => {
        runner: run_prepared_owner_multiplayer_transfer_cleared_validation_test,
        thread_name: "emulation-session-multiplayer-owner-clear-test",
        session_id: SessionId(225),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_locally_restarted_prepared_multiplayer_transfer_before_coordination => {
        runner: run_prepared_owner_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-multiplayer-owner-restart-test",
        session_id: SessionId(226),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        machine_index: 0,
    },
}

fn run_prepared_owner_multiplayer_mode_switch_validation_test(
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

        assert_eq!(
            step_error.message(),
            format!(
                "gba linked session observed machine {switched_machine_index} switch serial mode from Multiplayer to JoyBus after multiplayer coordination was prepared but before the session owner advanced it"
            )
        );

        for machine_index in 0..send_data_values.len() {
            assert_eq!(
                session
                    .machine(machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap(),
                None
            );
        }
    });
}

fn run_prepared_owner_multiplayer_send_data_mutation_validation_test(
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
        let mut session = build_multiplayer_validation_session(session_id, &send_data_values, mutated_machine_index, &mutated_send_data_bios);

        let expected_request = session
            .machine(mutated_machine_index)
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
                send_data: mutated_send_data,
                remaining_cycle_count,
                total_cycle_count,
            },
            unexpected_request => panic!("expected a prepared multiplayer transfer, found {unexpected_request:?}"),
        };

        let step_error = session.step(64).unwrap_err();

        assert_eq!(
            step_error.message(),
            format!(
                "gba linked session observed machine {mutated_machine_index} mutate its prepared Multiplayer transfer from {:?} to {:?} before the session owner coordinated it",
                expected_request, mutated_request
            )
        );

        for machine_index in 0..send_data_values.len() {
            let expected_transfer = if machine_index == mutated_machine_index {
                Some(mutated_request)
            } else {
                None
            };

            assert_eq!(
                session
                    .machine(machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap(),
                expected_transfer
            );
        }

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

fn run_prepared_owner_multiplayer_transfer_timing_reconfigured_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    reconfigured_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let reconfigured_timing_bios = build_serial_control_write_test_bios(0x2003);
        let mut session = build_multiplayer_validation_session(session_id, &send_data_values, reconfigured_machine_index, &reconfigured_timing_bios);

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

        for machine_index in 0..send_data_values.len() {
            if machine_index == reconfigured_machine_index {
                continue;
            }

            assert_eq!(
                session
                    .machine(machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap(),
                None
            );
        }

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

fn run_prepared_owner_multiplayer_transfer_cleared_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    cleared_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let cleared_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000)]);
        let mut session = build_multiplayer_validation_session(session_id, &send_data_values, cleared_machine_index, &cleared_transfer_bios);

        let step_error = session.step(64).unwrap_err();

        assert_eq!(
            step_error.message(),
            format!(
                "gba linked session observed machine {cleared_machine_index} clear its prepared Multiplayer transfer before the session owner coordinated it"
            )
        );

        for machine_index in 0..send_data_values.len() {
            assert_eq!(
                session
                    .machine(machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap(),
                None
            );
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

fn run_prepared_owner_multiplayer_local_restart_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    restarted_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let restarted_transfer_bios = build_serial_register_write_sequence_test_bios(&[(0x34, 0xC000), (0x34, 0x0000), (0x28, 0x2082)]);
        let mut session = build_multiplayer_validation_session(session_id, &send_data_values, restarted_machine_index, &restarted_transfer_bios);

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
        assert!(
            session
                .machine(restarted_machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .is_some()
        );

        for machine_index in 0..send_data_values.len() {
            if machine_index == restarted_machine_index {
                continue;
            }

            assert_eq!(
                session
                    .machine(machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap(),
                None
            );
        }

        assert!(
            restarted_serial_port_state
                .active_transfer_generation()
                .is_some()
        );
    });
}
