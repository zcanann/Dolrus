use super::super::super::gba_linked_session_test_support::*;
use super::super::guest_started_later_completion_tests::generate_guest_started_normal_later_completion_tests;
use super::super::guest_started_later_completion_tests::*;
use super::shared::*;

generate_guest_started_normal_later_completion_tests! {
    step_completes_guest_started_normal_8_transfers_on_a_later_session_owned_step => {
        runner: run_guest_started_normal_8_later_completion_test,
        thread_name: "emulation-session-guest-start-normal-8-later-completion-test",
        session_id: SessionId(265),
        send_data_values: &TWO_MACHINE_SEND_DATA,
    },
    step_completes_three_machine_guest_started_normal_8_transfers_on_a_later_session_owned_step => {
        runner: run_guest_started_normal_8_later_completion_test,
        thread_name: "emulation-session-three-machine-guest-start-normal-8-later-completion-test",
        session_id: SessionId(266),
        send_data_values: &THREE_MACHINE_SEND_DATA,
    },
    step_completes_four_machine_guest_started_normal_8_transfers_on_a_later_session_owned_step => {
        runner: run_guest_started_normal_8_later_completion_test,
        thread_name: "emulation-session-four-machine-guest-start-normal-8-later-completion-test",
        session_id: SessionId(267),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
    },
    step_consumes_post_completion_cycles_for_guest_started_normal_8_serial_irqs => {
        runner: run_guest_started_normal_8_serial_irq_timing_test,
        thread_name: "emulation-session-guest-start-normal-8-serial-irq-timing-test",
        session_id: SessionId(390),
        send_data_values: &TWO_MACHINE_SEND_DATA,
    },
    step_consumes_post_completion_cycles_for_three_machine_guest_started_normal_8_serial_irqs => {
        runner: run_guest_started_normal_8_serial_irq_timing_test,
        thread_name: "emulation-session-three-machine-guest-start-normal-8-serial-irq-timing-test",
        session_id: SessionId(391),
        send_data_values: &THREE_MACHINE_SEND_DATA,
    },
    step_consumes_post_completion_cycles_for_four_machine_guest_started_normal_8_serial_irqs => {
        runner: run_guest_started_normal_8_serial_irq_timing_test,
        thread_name: "emulation-session-four-machine-guest-start-normal-8-serial-irq-timing-test",
        session_id: SessionId(392),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
    },
}
