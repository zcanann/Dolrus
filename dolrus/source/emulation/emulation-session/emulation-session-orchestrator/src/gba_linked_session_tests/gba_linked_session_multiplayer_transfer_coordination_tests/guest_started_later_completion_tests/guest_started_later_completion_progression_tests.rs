use super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_test_common::*;
use super::guest_started_later_completion_test_matrix::*;

const TWO_MACHINE_SEND_DATA: [u16; 2] = [0x1111, 0x2222];
const THREE_MACHINE_SEND_DATA: [u16; 3] = [0x1111, 0x2222, 0x3333];
const FOUR_MACHINE_SEND_DATA: [u16; 4] = [0x1111, 0x2222, 0x3333, 0x4444];

const TWO_MACHINE_RECEIVE_DATA: [u16; 4] = [0x1111, 0x2222, 0xFFFF, 0xFFFF];
const THREE_MACHINE_RECEIVE_DATA: [u16; 4] = [0x1111, 0x2222, 0x3333, 0xFFFF];
const FOUR_MACHINE_RECEIVE_DATA: [u16; 4] = [0x1111, 0x2222, 0x3333, 0x4444];

generate_guest_started_multiplayer_later_completion_tests! {
    step_propagates_guest_started_multiplayer_transfers_once_machine_0_exposes_a_fresh_master_transfer => {
        runner: run_guest_started_multiplayer_propagation_test,
        thread_name: "emulation-session-guest-start-multiplayer-propagation-test",
        session_id: SessionId(235),
        send_data_values: &TWO_MACHINE_SEND_DATA,
    },
    step_propagates_three_machine_guest_started_multiplayer_transfers_once_machine_0_exposes_a_fresh_master_transfer => {
        runner: run_guest_started_multiplayer_propagation_test,
        thread_name: "emulation-session-three-machine-guest-start-multiplayer-propagation-test",
        session_id: SessionId(404),
        send_data_values: &THREE_MACHINE_SEND_DATA,
    },
    step_propagates_four_machine_guest_started_multiplayer_transfers_once_machine_0_exposes_a_fresh_master_transfer => {
        runner: run_guest_started_multiplayer_propagation_test,
        thread_name: "emulation-session-four-machine-guest-start-multiplayer-propagation-test",
        session_id: SessionId(405),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
    },
    step_keeps_guest_started_multiplayer_transfers_pending_when_machine_step_budget_exceeds_transfer_cycles => {
        runner: run_guest_started_multiplayer_same_step_budget_test,
        thread_name: "emulation-session-guest-start-multiplayer-same-step-budget-test",
        session_id: SessionId(241),
        send_data_values: &TWO_MACHINE_SEND_DATA,
    },
    step_keeps_three_machine_guest_started_multiplayer_transfers_pending_when_machine_step_budget_exceeds_transfer_cycles => {
        runner: run_guest_started_multiplayer_same_step_budget_test,
        thread_name: "emulation-session-three-machine-guest-start-multiplayer-same-step-budget-test",
        session_id: SessionId(406),
        send_data_values: &THREE_MACHINE_SEND_DATA,
    },
    step_keeps_four_machine_guest_started_multiplayer_transfers_pending_when_machine_step_budget_exceeds_transfer_cycles => {
        runner: run_guest_started_multiplayer_same_step_budget_test,
        thread_name: "emulation-session-four-machine-guest-start-multiplayer-same-step-budget-test",
        session_id: SessionId(407),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
    },
    step_completes_guest_started_multiplayer_transfers_on_a_later_session_owned_step => {
        runner: run_guest_started_multiplayer_later_completion_test,
        thread_name: "emulation-session-guest-start-multiplayer-later-completion-test",
        session_id: SessionId(242),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (&TWO_MACHINE_RECEIVE_DATA),
    },
    step_completes_three_machine_guest_started_multiplayer_transfers_on_a_later_session_owned_step => {
        runner: run_guest_started_multiplayer_later_completion_test,
        thread_name: "emulation-session-three-machine-guest-start-multiplayer-later-completion-test",
        session_id: SessionId(243),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (&THREE_MACHINE_RECEIVE_DATA),
    },
    step_completes_four_machine_guest_started_multiplayer_transfers_on_a_later_session_owned_step => {
        runner: run_guest_started_multiplayer_later_completion_test,
        thread_name: "emulation-session-four-machine-guest-start-multiplayer-later-completion-test",
        session_id: SessionId(244),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (&FOUR_MACHINE_RECEIVE_DATA),
    },
    step_consumes_post_completion_cycles_for_guest_started_multiplayer_serial_irqs => {
        runner: run_guest_started_multiplayer_serial_irq_timing_test,
        thread_name: "emulation-session-guest-start-multiplayer-serial-irq-timing-test",
        session_id: SessionId(387),
        send_data_values: &TWO_MACHINE_SEND_DATA,
    },
    step_consumes_post_completion_cycles_for_three_machine_guest_started_multiplayer_serial_irqs => {
        runner: run_guest_started_multiplayer_serial_irq_timing_test,
        thread_name: "emulation-session-three-machine-guest-start-multiplayer-serial-irq-timing-test",
        session_id: SessionId(388),
        send_data_values: &THREE_MACHINE_SEND_DATA,
    },
    step_consumes_post_completion_cycles_for_four_machine_guest_started_multiplayer_serial_irqs => {
        runner: run_guest_started_multiplayer_serial_irq_timing_test,
        thread_name: "emulation-session-four-machine-guest-start-multiplayer-serial-irq-timing-test",
        session_id: SessionId(389),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
    },
}
