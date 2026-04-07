use super::super::super::super::gba_linked_session_test_support::*;
use super::super::guest_started_later_completion_test_common::*;
use super::super::guest_started_later_completion_test_matrix::*;
use super::shared::*;

generate_guest_started_multiplayer_later_completion_tests! {
    step_rejects_primary_machine_partial_transfer_disappearance_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test,
        thread_name: "emulation-session-primary-guest-start-multiplayer-partial-disappearance-test",
        session_id: SessionId(323),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (0, TWO_MACHINE_RECEIVE_DATA),
    },
    step_rejects_second_machine_partial_transfer_disappearance_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test,
        thread_name: "emulation-session-second-machine-guest-start-multiplayer-partial-disappearance-test",
        session_id: SessionId(324),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (1, TWO_MACHINE_RECEIVE_DATA),
    },
    step_rejects_second_machine_partial_transfer_disappearance_before_guest_started_later_completion_in_three_machine_sessions => {
        runner: run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test,
        thread_name: "emulation-session-second-machine-three-machine-guest-start-multiplayer-partial-disappearance-test",
        session_id: SessionId(431),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (1, THREE_MACHINE_RECEIVE_DATA),
    },
    step_rejects_second_machine_partial_transfer_disappearance_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test,
        thread_name: "emulation-session-second-machine-four-machine-guest-start-multiplayer-partial-disappearance-test",
        session_id: SessionId(432),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (1, FOUR_MACHINE_RECEIVE_DATA),
    },
    step_rejects_third_machine_partial_transfer_disappearance_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test,
        thread_name: "emulation-session-third-machine-four-machine-guest-start-multiplayer-partial-disappearance-test",
        session_id: SessionId(433),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (2, FOUR_MACHINE_RECEIVE_DATA),
    },
    step_rejects_third_machine_partial_transfer_disappearance_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test,
        thread_name: "emulation-session-three-machine-guest-start-multiplayer-partial-disappearance-test",
        session_id: SessionId(400),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (2, THREE_MACHINE_RECEIVE_DATA),
    },
    step_rejects_fourth_machine_partial_transfer_disappearance_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test,
        thread_name: "emulation-session-four-machine-guest-start-multiplayer-partial-disappearance-test",
        session_id: SessionId(401),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (3, FOUR_MACHINE_RECEIVE_DATA),
    },
    step_rejects_fully_cleared_guest_started_multiplayer_transfer_before_later_completion => {
        runner: run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test,
        thread_name: "emulation-session-guest-start-multiplayer-full-disappearance-test",
        session_id: SessionId(325),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (TWO_MACHINE_RECEIVE_DATA),
    },
    step_rejects_fully_cleared_three_machine_guest_started_multiplayer_transfer_before_later_completion => {
        runner: run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test,
        thread_name: "emulation-session-three-machine-guest-start-multiplayer-full-disappearance-test",
        session_id: SessionId(402),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (THREE_MACHINE_RECEIVE_DATA),
    },
    step_rejects_fully_cleared_four_machine_guest_started_multiplayer_transfer_before_later_completion => {
        runner: run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test,
        thread_name: "emulation-session-four-machine-guest-start-multiplayer-full-disappearance-test",
        session_id: SessionId(403),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (FOUR_MACHINE_RECEIVE_DATA),
    },
}
