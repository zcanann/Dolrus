use super::super::super::gba_linked_session_test_support::*;
use super::super::guest_started_later_completion_tests::generate_guest_started_normal_later_completion_tests;
use super::super::guest_started_later_completion_tests::*;
use super::shared::*;

generate_guest_started_normal_later_completion_tests! {
    step_completes_guest_started_normal_32_transfers_on_a_later_session_owned_step => {
        runner: run_guest_started_normal_32_later_completion_test,
        thread_name: "emulation-session-guest-start-normal-32-later-completion-test",
        session_id: SessionId(271),
        send_data_values: &TWO_MACHINE_SEND_DATA,
    },
    step_completes_three_machine_guest_started_normal_32_transfers_on_a_later_session_owned_step => {
        runner: run_guest_started_normal_32_later_completion_test,
        thread_name: "emulation-session-three-machine-guest-start-normal-32-later-completion-test",
        session_id: SessionId(272),
        send_data_values: &THREE_MACHINE_SEND_DATA,
    },
    step_completes_four_machine_guest_started_normal_32_transfers_on_a_later_session_owned_step => {
        runner: run_guest_started_normal_32_later_completion_test,
        thread_name: "emulation-session-four-machine-guest-start-normal-32-later-completion-test",
        session_id: SessionId(273),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
    },
    step_consumes_post_completion_cycles_for_guest_started_normal_32_serial_irqs => {
        runner: run_guest_started_normal_32_serial_irq_timing_test,
        thread_name: "emulation-session-guest-start-normal-32-serial-irq-timing-test",
        session_id: SessionId(393),
        send_data_values: &TWO_MACHINE_SEND_DATA,
    },
    step_consumes_post_completion_cycles_for_three_machine_guest_started_normal_32_serial_irqs => {
        runner: run_guest_started_normal_32_serial_irq_timing_test,
        thread_name: "emulation-session-three-machine-guest-start-normal-32-serial-irq-timing-test",
        session_id: SessionId(394),
        send_data_values: &THREE_MACHINE_SEND_DATA,
    },
    step_consumes_post_completion_cycles_for_four_machine_guest_started_normal_32_serial_irqs => {
        runner: run_guest_started_normal_32_serial_irq_timing_test,
        thread_name: "emulation-session-four-machine-guest-start-normal-32-serial-irq-timing-test",
        session_id: SessionId(395),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
    },
}
