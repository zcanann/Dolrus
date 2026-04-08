use super::super::super::gba_linked_session_test_support::*;
use super::super::guest_execution_validation_test_matrix::*;
use super::guest_execution_validation_test_support::*;

generate_multiplayer_guest_execution_validation_tests! {
    step_rejects_guest_started_secondary_multiplayer_transfers_before_session_propagation => {
        runner: run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test,
        thread_name: "emulation-session-multiplayer-secondary-start-test",
        session_id: SessionId(134),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_guest_started_multiplayer_transfer_before_session_propagation_in_three_machine_sessions => {
        runner: run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test,
        thread_name: "emulation-session-multiplayer-second-machine-three-machine-secondary-start-test",
        session_id: SessionId(408),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_second_machine_guest_started_multiplayer_transfer_before_session_propagation_in_four_machine_sessions => {
        runner: run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test,
        thread_name: "emulation-session-multiplayer-second-machine-four-machine-secondary-start-test",
        session_id: SessionId(409),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 1,
    },
    step_rejects_third_machine_guest_started_multiplayer_transfer_before_session_propagation_in_four_machine_sessions => {
        runner: run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test,
        thread_name: "emulation-session-multiplayer-third-machine-four-machine-secondary-start-test",
        session_id: SessionId(410),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 2,
    },
    step_rejects_fourth_machine_guest_started_multiplayer_transfer_before_session_propagation => {
        runner: run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test,
        thread_name: "emulation-session-multiplayer-fourth-machine-secondary-start-test",
        session_id: SessionId(175),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 3,
    },
    step_rejects_third_machine_guest_started_multiplayer_transfer_before_session_propagation => {
        runner: run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test,
        thread_name: "emulation-session-multiplayer-third-machine-secondary-start-test",
        session_id: SessionId(156),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 2,
    },
}

fn run_guest_started_secondary_multiplayer_transfer_before_session_propagation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    guest_started_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let guest_start_bios = build_serial_control_write_test_bios(0x2082);
        let mut session = build_multiplayer_validation_session(session_id, &send_data_values, guest_started_machine_index, &guest_start_bios);

        let step_error = session.step(64).unwrap_err();
        let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

        assert_eq!(
            step_error.message(),
            format!(
                "gba linked session observed machine {guest_started_machine_index} locally start a Multiplayer transfer before the session owner propagated it"
            )
        );

        for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
            let expected_transfer = if machine_index == 0 || machine_index == guest_started_machine_index {
                Some(GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: (send_data_values.len() - 1) as u8,
                    device_id: machine_index as u8,
                    send_data: *send_data_value,
                    remaining_cycle_count: expected_cycle_count,
                    total_cycle_count: expected_cycle_count,
                })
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
    });
}
