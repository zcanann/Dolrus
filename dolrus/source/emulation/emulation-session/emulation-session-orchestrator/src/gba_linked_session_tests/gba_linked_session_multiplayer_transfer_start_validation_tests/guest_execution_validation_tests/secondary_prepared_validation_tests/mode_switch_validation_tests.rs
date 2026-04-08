use super::super::super::super::gba_linked_session_test_support::*;
use super::super::super::guest_execution_validation_test_matrix::*;
use super::super::guest_execution_validation_test_support::*;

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
    step_rejects_third_machine_mode_switches_after_multiplayer_coordination_was_prepared_in_four_machine_sessions => {
        runner: run_prepared_secondary_multiplayer_mode_switch_validation_test,
        thread_name: "emulation-session-multiplayer-third-machine-four-machine-mode-mutation-test",
        session_id: SessionId(623),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_mode_switches_after_multiplayer_coordination_was_prepared => {
        runner: run_prepared_secondary_multiplayer_mode_switch_validation_test,
        thread_name: "emulation-session-multiplayer-fourth-machine-mode-mutation-test",
        session_id: SessionId(170),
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
