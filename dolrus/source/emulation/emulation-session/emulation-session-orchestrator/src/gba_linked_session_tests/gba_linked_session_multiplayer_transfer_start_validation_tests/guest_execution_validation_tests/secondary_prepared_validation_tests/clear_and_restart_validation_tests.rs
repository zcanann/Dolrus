use super::super::super::super::gba_linked_session_test_support::*;
use super::super::super::guest_execution_validation_test_matrix::*;
use super::super::guest_execution_validation_test_support::*;

generate_multiplayer_guest_execution_validation_tests! {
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
    step_rejects_third_machine_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination_in_four_machine_sessions => {
        runner: run_prepared_secondary_multiplayer_transfer_cleared_validation_test,
        thread_name: "emulation-session-multiplayer-third-machine-four-machine-clear-test",
        session_id: SessionId(624),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination => {
        runner: run_prepared_secondary_multiplayer_transfer_cleared_validation_test,
        thread_name: "emulation-session-multiplayer-fourth-machine-clear-test",
        session_id: SessionId(172),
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
    step_rejects_third_machine_locally_restarted_prepared_multiplayer_transfer_before_coordination_in_four_machine_sessions => {
        runner: run_prepared_secondary_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-multiplayer-third-machine-four-machine-restart-test",
        session_id: SessionId(625),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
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
