use super::super::super::super::gba_linked_session_test_support::*;
use super::super::super::guest_execution_validation_test_matrix::*;
use super::super::guest_execution_validation_test_support::*;

generate_multiplayer_guest_execution_validation_tests! {
    step_rejects_session_owner_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination => {
        runner: run_prepared_owner_multiplayer_transfer_cleared_validation_test,
        thread_name: "emulation-session-multiplayer-owner-clear-test",
        session_id: SessionId(225),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination_in_three_machine_sessions => {
        runner: run_prepared_owner_multiplayer_transfer_cleared_validation_test,
        thread_name: "emulation-session-multiplayer-owner-three-machine-clear-test",
        session_id: SessionId(607),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_multiplayer_transfer_cleared_by_guest_execution_before_coordination_in_four_machine_sessions => {
        runner: run_prepared_owner_multiplayer_transfer_cleared_validation_test,
        thread_name: "emulation-session-multiplayer-owner-four-machine-clear-test",
        session_id: SessionId(608),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_locally_restarted_prepared_multiplayer_transfer_before_coordination => {
        runner: run_prepared_owner_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-multiplayer-owner-restart-test",
        session_id: SessionId(226),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_locally_restarted_prepared_multiplayer_transfer_before_coordination_in_three_machine_sessions => {
        runner: run_prepared_owner_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-multiplayer-owner-three-machine-restart-test",
        session_id: SessionId(609),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_locally_restarted_prepared_multiplayer_transfer_before_coordination_in_four_machine_sessions => {
        runner: run_prepared_owner_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-multiplayer-owner-four-machine-restart-test",
        session_id: SessionId(610),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 0,
    },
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
