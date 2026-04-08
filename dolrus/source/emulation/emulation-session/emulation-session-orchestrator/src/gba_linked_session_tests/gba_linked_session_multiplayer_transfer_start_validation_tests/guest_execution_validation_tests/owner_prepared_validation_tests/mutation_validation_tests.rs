use super::super::super::super::gba_linked_session_test_support::*;
use super::super::super::guest_execution_validation_test_matrix::*;
use super::super::guest_execution_validation_test_support::*;

generate_multiplayer_guest_execution_validation_tests! {
    step_rejects_session_owner_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination => {
        runner: run_prepared_owner_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-multiplayer-owner-send-data-mutation-test",
        session_id: SessionId(223),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        machine_index: 0,
        extra_args: (TWO_MACHINE_MUTATED_SEND_DATA),
    },
    step_rejects_session_owner_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination_in_three_machine_sessions => {
        runner: run_prepared_owner_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-multiplayer-owner-three-machine-send-data-mutation-test",
        session_id: SessionId(601),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 0,
        extra_args: (THREE_MACHINE_MUTATED_SEND_DATA),
    },
    step_rejects_session_owner_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination_in_four_machine_sessions => {
        runner: run_prepared_owner_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-multiplayer-owner-four-machine-send-data-mutation-test",
        session_id: SessionId(602),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 0,
        extra_args: (FOUR_MACHINE_MUTATED_SEND_DATA),
    },
    step_rejects_session_owner_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination => {
        runner: run_prepared_owner_multiplayer_transfer_timing_reconfigured_validation_test,
        thread_name: "emulation-session-multiplayer-owner-cycle-mutation-test",
        session_id: SessionId(224),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination_in_three_machine_sessions => {
        runner: run_prepared_owner_multiplayer_transfer_timing_reconfigured_validation_test,
        thread_name: "emulation-session-multiplayer-owner-three-machine-cycle-mutation-test",
        session_id: SessionId(603),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination_in_four_machine_sessions => {
        runner: run_prepared_owner_multiplayer_transfer_timing_reconfigured_validation_test,
        thread_name: "emulation-session-multiplayer-owner-four-machine-cycle-mutation-test",
        session_id: SessionId(604),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 0,
    },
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
