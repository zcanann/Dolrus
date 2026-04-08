use super::super::super::super::gba_linked_session_test_support::*;
use super::super::super::guest_execution_validation_test_matrix::*;
use super::super::guest_execution_validation_test_support::*;

generate_multiplayer_guest_execution_validation_tests! {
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
    step_rejects_third_machine_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination_in_four_machine_sessions => {
        runner: run_prepared_secondary_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-multiplayer-third-machine-four-machine-send-data-mutation-test",
        session_id: SessionId(621),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 2,
        extra_args: (FOUR_MACHINE_MUTATED_SEND_DATA),
    },
    step_rejects_fourth_machine_prepared_multiplayer_send_data_mutated_by_guest_execution_before_coordination => {
        runner: run_prepared_secondary_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-multiplayer-fourth-machine-send-data-mutation-test",
        session_id: SessionId(171),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 3,
        extra_args: (FOUR_MACHINE_MUTATED_SEND_DATA),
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
    step_rejects_third_machine_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination_in_four_machine_sessions => {
        runner: run_prepared_secondary_multiplayer_transfer_timing_reconfigured_validation_test,
        thread_name: "emulation-session-multiplayer-third-machine-four-machine-cycle-mutation-test",
        session_id: SessionId(622),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_prepared_multiplayer_transfer_timing_reconfigured_by_guest_execution_before_coordination => {
        runner: run_prepared_secondary_multiplayer_transfer_timing_reconfigured_validation_test,
        thread_name: "emulation-session-multiplayer-fourth-machine-cycle-mutation-test",
        session_id: SessionId(173),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 3,
    },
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
