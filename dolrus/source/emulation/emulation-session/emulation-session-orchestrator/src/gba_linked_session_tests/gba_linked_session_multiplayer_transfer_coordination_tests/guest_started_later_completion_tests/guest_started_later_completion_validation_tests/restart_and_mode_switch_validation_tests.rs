use super::super::super::super::gba_linked_session_test_support::*;
use super::super::guest_started_later_completion_test_common::*;
use super::super::guest_started_later_completion_test_matrix::*;
use super::shared::*;

generate_guest_started_multiplayer_later_completion_tests! {
    step_rejects_primary_machine_locally_restarted_transfer_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-primary-guest-start-multiplayer-restart-test",
        session_id: SessionId(319),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (0),
    },
    step_rejects_second_machine_locally_restarted_transfer_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-second-machine-guest-start-multiplayer-restart-test",
        session_id: SessionId(320),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_second_machine_locally_restarted_transfer_before_guest_started_later_completion_in_three_machine_sessions => {
        runner: run_guest_started_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-second-machine-three-machine-guest-start-multiplayer-restart-test",
        session_id: SessionId(427),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_second_machine_locally_restarted_transfer_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-second-machine-four-machine-guest-start-multiplayer-restart-test",
        session_id: SessionId(428),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_third_machine_locally_restarted_transfer_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-third-machine-four-machine-guest-start-multiplayer-restart-test",
        session_id: SessionId(433),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (2),
    },
    step_rejects_third_machine_locally_restarted_transfer_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-three-machine-guest-start-multiplayer-restart-test",
        session_id: SessionId(396),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (2),
    },
    step_rejects_fourth_machine_locally_restarted_transfer_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_local_restart_validation_test,
        thread_name: "emulation-session-four-machine-guest-start-multiplayer-restart-test",
        session_id: SessionId(397),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (3),
    },
    step_rejects_primary_machine_mode_switch_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_later_completion_mode_switch_test,
        thread_name: "emulation-session-primary-guest-start-multiplayer-mode-switch-test",
        session_id: SessionId(321),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (0),
    },
    step_rejects_second_machine_mode_switch_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_later_completion_mode_switch_test,
        thread_name: "emulation-session-second-machine-guest-start-multiplayer-mode-switch-test",
        session_id: SessionId(322),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_second_machine_mode_switch_before_guest_started_later_completion_in_three_machine_sessions => {
        runner: run_guest_started_multiplayer_later_completion_mode_switch_test,
        thread_name: "emulation-session-second-machine-three-machine-guest-start-multiplayer-mode-switch-test",
        session_id: SessionId(429),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_second_machine_mode_switch_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_later_completion_mode_switch_test,
        thread_name: "emulation-session-second-machine-four-machine-guest-start-multiplayer-mode-switch-test",
        session_id: SessionId(430),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_third_machine_mode_switch_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_later_completion_mode_switch_test,
        thread_name: "emulation-session-third-machine-four-machine-guest-start-multiplayer-mode-switch-test",
        session_id: SessionId(434),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (2),
    },
    step_rejects_third_machine_mode_switch_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_later_completion_mode_switch_test,
        thread_name: "emulation-session-three-machine-guest-start-multiplayer-mode-switch-test",
        session_id: SessionId(398),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (2),
    },
    step_rejects_fourth_machine_mode_switch_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_later_completion_mode_switch_test,
        thread_name: "emulation-session-four-machine-guest-start-multiplayer-mode-switch-test",
        session_id: SessionId(399),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (3),
    },
}

fn run_guest_started_multiplayer_local_restart_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
) {
    let machine_count = send_data_values.len();

    run_guest_started_multiplayer_later_completion_validation_test(
        thread_name,
        session_id,
        send_data_values,
        move |session| build_guest_started_multiplayer_local_restart_error_message(session, mutated_machine_index),
        move |session| {
            assert_eq!(
                session
                    .machine(mutated_machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .mode(),
                GbaSerialMode::Multiplayer
            );
            assert_eq!(
                active_multiplayer_remaining_cycle_count(session.machine(mutated_machine_index).unwrap()),
                active_multiplayer_cycle_count(session.machine(mutated_machine_index).unwrap())
            );
            for machine_index in 0..machine_count {
                if machine_index == mutated_machine_index {
                    continue;
                }

                assert!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap()
                        .is_some()
                );
            }
        },
    );
}
