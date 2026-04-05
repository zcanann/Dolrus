use super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_test_common::*;

#[test]
fn step_propagates_guest_started_multiplayer_transfers_once_machine_0_exposes_a_fresh_master_transfer() {
    run_guest_started_multiplayer_propagation_test("emulation-session-guest-start-multiplayer-propagation-test", SessionId(235), &[0x1111, 0x2222]);
}

#[test]
fn step_propagates_three_machine_guest_started_multiplayer_transfers_once_machine_0_exposes_a_fresh_master_transfer() {
    run_guest_started_multiplayer_propagation_test(
        "emulation-session-three-machine-guest-start-multiplayer-propagation-test",
        SessionId(404),
        &[0x1111, 0x2222, 0x3333],
    );
}

#[test]
fn step_propagates_four_machine_guest_started_multiplayer_transfers_once_machine_0_exposes_a_fresh_master_transfer() {
    run_guest_started_multiplayer_propagation_test(
        "emulation-session-four-machine-guest-start-multiplayer-propagation-test",
        SessionId(405),
        &[0x1111, 0x2222, 0x3333, 0x4444],
    );
}

#[test]
fn step_keeps_guest_started_multiplayer_transfers_pending_when_machine_step_budget_exceeds_transfer_cycles() {
    run_guest_started_multiplayer_same_step_budget_test(
        "emulation-session-guest-start-multiplayer-same-step-budget-test",
        SessionId(241),
        &[0x1111, 0x2222],
    );
}

#[test]
fn step_keeps_three_machine_guest_started_multiplayer_transfers_pending_when_machine_step_budget_exceeds_transfer_cycles() {
    run_guest_started_multiplayer_same_step_budget_test(
        "emulation-session-three-machine-guest-start-multiplayer-same-step-budget-test",
        SessionId(406),
        &[0x1111, 0x2222, 0x3333],
    );
}

#[test]
fn step_keeps_four_machine_guest_started_multiplayer_transfers_pending_when_machine_step_budget_exceeds_transfer_cycles() {
    run_guest_started_multiplayer_same_step_budget_test(
        "emulation-session-four-machine-guest-start-multiplayer-same-step-budget-test",
        SessionId(407),
        &[0x1111, 0x2222, 0x3333, 0x4444],
    );
}

#[test]
fn step_completes_guest_started_multiplayer_transfers_on_a_later_session_owned_step() {
    run_guest_started_multiplayer_later_completion_test(
        "emulation-session-guest-start-multiplayer-later-completion-test",
        SessionId(242),
        &[0x1111, 0x2222],
        &[0x1111, 0x2222, 0xFFFF, 0xFFFF],
    );
}

#[test]
fn step_completes_three_machine_guest_started_multiplayer_transfers_on_a_later_session_owned_step() {
    run_guest_started_multiplayer_later_completion_test(
        "emulation-session-three-machine-guest-start-multiplayer-later-completion-test",
        SessionId(243),
        &[0x1111, 0x2222, 0x3333],
        &[0x1111, 0x2222, 0x3333, 0xFFFF],
    );
}

#[test]
fn step_completes_four_machine_guest_started_multiplayer_transfers_on_a_later_session_owned_step() {
    run_guest_started_multiplayer_later_completion_test(
        "emulation-session-four-machine-guest-start-multiplayer-later-completion-test",
        SessionId(244),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        &[0x1111, 0x2222, 0x3333, 0x4444],
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_guest_started_multiplayer_serial_irqs() {
    run_guest_started_multiplayer_serial_irq_timing_test(
        "emulation-session-guest-start-multiplayer-serial-irq-timing-test",
        SessionId(387),
        &[0x1111, 0x2222],
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_three_machine_guest_started_multiplayer_serial_irqs() {
    run_guest_started_multiplayer_serial_irq_timing_test(
        "emulation-session-three-machine-guest-start-multiplayer-serial-irq-timing-test",
        SessionId(388),
        &[0x1111, 0x2222, 0x3333],
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_four_machine_guest_started_multiplayer_serial_irqs() {
    run_guest_started_multiplayer_serial_irq_timing_test(
        "emulation-session-four-machine-guest-start-multiplayer-serial-irq-timing-test",
        SessionId(389),
        &[0x1111, 0x2222, 0x3333, 0x4444],
    );
}
