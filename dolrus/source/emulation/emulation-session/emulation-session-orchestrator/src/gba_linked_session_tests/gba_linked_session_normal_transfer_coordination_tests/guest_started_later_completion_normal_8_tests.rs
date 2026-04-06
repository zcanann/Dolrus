use super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_tests::*;

#[test]
fn step_completes_guest_started_normal_8_transfers_on_a_later_session_owned_step() {
    run_guest_started_normal_8_later_completion_test("emulation-session-guest-start-normal-8-later-completion-test", SessionId(265), &[0x11, 0x22]);
}

#[test]
fn step_completes_three_machine_guest_started_normal_8_transfers_on_a_later_session_owned_step() {
    run_guest_started_normal_8_later_completion_test(
        "emulation-session-three-machine-guest-start-normal-8-later-completion-test",
        SessionId(266),
        &[0x11, 0x22, 0x33],
    );
}

#[test]
fn step_completes_four_machine_guest_started_normal_8_transfers_on_a_later_session_owned_step() {
    run_guest_started_normal_8_later_completion_test(
        "emulation-session-four-machine-guest-start-normal-8-later-completion-test",
        SessionId(267),
        &[0x11, 0x22, 0x33, 0x44],
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_guest_started_normal_8_serial_irqs() {
    run_guest_started_normal_8_serial_irq_timing_test("emulation-session-guest-start-normal-8-serial-irq-timing-test", SessionId(390), &[0x11, 0x22]);
}

#[test]
fn step_consumes_post_completion_cycles_for_three_machine_guest_started_normal_8_serial_irqs() {
    run_guest_started_normal_8_serial_irq_timing_test(
        "emulation-session-three-machine-guest-start-normal-8-serial-irq-timing-test",
        SessionId(391),
        &[0x11, 0x22, 0x33],
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_four_machine_guest_started_normal_8_serial_irqs() {
    run_guest_started_normal_8_serial_irq_timing_test(
        "emulation-session-four-machine-guest-start-normal-8-serial-irq-timing-test",
        SessionId(392),
        &[0x11, 0x22, 0x33, 0x44],
    );
}

#[test]
fn step_rejects_fully_cleared_guest_started_normal_8_transfer_before_later_completion() {
    run_guest_started_normal_8_later_completion_full_disappearance_test(
        "emulation-session-guest-start-normal-8-full-disappearance-test",
        SessionId(268),
        &[0x11, 0x22],
    );
}

#[test]
fn step_rejects_fully_cleared_three_machine_guest_started_normal_8_transfer_before_later_completion() {
    run_guest_started_normal_8_later_completion_full_disappearance_test(
        "emulation-session-three-machine-guest-start-normal-8-full-disappearance-test",
        SessionId(269),
        &[0x11, 0x22, 0x33],
    );
}

#[test]
fn step_rejects_fully_cleared_four_machine_guest_started_normal_8_transfer_before_later_completion() {
    run_guest_started_normal_8_later_completion_full_disappearance_test(
        "emulation-session-four-machine-guest-start-normal-8-full-disappearance-test",
        SessionId(270),
        &[0x11, 0x22, 0x33, 0x44],
    );
}

#[test]
fn step_rejects_second_machine_partial_guest_started_normal_8_transfer_disappearance_before_later_completion_in_three_machine_sessions() {
    run_guest_started_normal_8_later_completion_partial_disappearance_test(
        "emulation-session-second-machine-three-machine-guest-start-normal-8-partial-disappearance-test",
        SessionId(433),
        &[0x11, 0x22, 0x33],
        1,
    );
}

#[test]
fn step_rejects_second_machine_partial_guest_started_normal_8_transfer_disappearance_before_later_completion_in_four_machine_sessions() {
    run_guest_started_normal_8_later_completion_partial_disappearance_test(
        "emulation-session-second-machine-four-machine-guest-start-normal-8-partial-disappearance-test",
        SessionId(434),
        &[0x11, 0x22, 0x33, 0x44],
        1,
    );
}

#[test]
fn step_rejects_third_machine_partial_guest_started_normal_8_transfer_disappearance_before_later_completion() {
    run_guest_started_normal_8_later_completion_partial_disappearance_test(
        "emulation-session-three-machine-guest-start-normal-8-partial-disappearance-test",
        SessionId(277),
        &[0x11, 0x22, 0x33],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_partial_guest_started_normal_8_transfer_disappearance_before_later_completion() {
    run_guest_started_normal_8_later_completion_partial_disappearance_test(
        "emulation-session-four-machine-guest-start-normal-8-partial-disappearance-test",
        SessionId(278),
        &[0x11, 0x22, 0x33, 0x44],
        3,
    );
}

#[test]
fn step_rejects_primary_guest_started_normal_8_send_data_mutation_before_later_completion() {
    run_guest_started_normal_8_later_completion_request_mutation_test(
        "emulation-session-primary-guest-start-normal-8-send-data-mutation-test",
        SessionId(301),
        &[0x11, 0x22],
        0,
        0x44,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_send_data_mutation_before_later_completion() {
    run_guest_started_normal_8_later_completion_request_mutation_test(
        "emulation-session-second-machine-guest-start-normal-8-send-data-mutation-test",
        SessionId(307),
        &[0x11, 0x22],
        1,
        0x44,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_send_data_mutation_before_later_completion_in_three_machine_sessions() {
    run_guest_started_normal_8_later_completion_request_mutation_test(
        "emulation-session-second-machine-three-machine-guest-start-normal-8-send-data-mutation-test",
        SessionId(435),
        &[0x11, 0x22, 0x33],
        1,
        0x44,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_send_data_mutation_before_later_completion_in_four_machine_sessions() {
    run_guest_started_normal_8_later_completion_request_mutation_test(
        "emulation-session-second-machine-four-machine-guest-start-normal-8-send-data-mutation-test",
        SessionId(436),
        &[0x11, 0x22, 0x33, 0x44],
        1,
        0x55,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_normal_8_send_data_mutation_before_later_completion() {
    run_guest_started_normal_8_later_completion_request_mutation_test(
        "emulation-session-three-machine-guest-start-normal-8-send-data-mutation-test",
        SessionId(279),
        &[0x11, 0x22, 0x33],
        2,
        0x44,
    );
}

#[test]
fn step_rejects_fourth_machine_guest_started_normal_8_send_data_mutation_before_later_completion() {
    run_guest_started_normal_8_later_completion_request_mutation_test(
        "emulation-session-four-machine-guest-start-normal-8-send-data-mutation-test",
        SessionId(280),
        &[0x11, 0x22, 0x33, 0x44],
        3,
        0x55,
    );
}

#[test]
fn step_rejects_primary_guest_started_normal_8_remaining_cycle_drift_before_later_completion() {
    run_guest_started_normal_8_later_completion_remaining_cycle_divergence_test(
        "emulation-session-primary-guest-start-normal-8-remaining-cycle-drift-test",
        SessionId(453),
        &[0x11, 0x22],
        0,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_remaining_cycle_drift_before_later_completion() {
    run_guest_started_normal_8_later_completion_remaining_cycle_divergence_test(
        "emulation-session-second-machine-guest-start-normal-8-remaining-cycle-drift-test",
        SessionId(454),
        &[0x11, 0x22],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_remaining_cycle_drift_before_later_completion_in_three_machine_sessions() {
    run_guest_started_normal_8_later_completion_remaining_cycle_divergence_test(
        "emulation-session-second-machine-three-machine-guest-start-normal-8-remaining-cycle-drift-test",
        SessionId(455),
        &[0x11, 0x22, 0x33],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_remaining_cycle_drift_before_later_completion_in_four_machine_sessions() {
    run_guest_started_normal_8_later_completion_remaining_cycle_divergence_test(
        "emulation-session-second-machine-four-machine-guest-start-normal-8-remaining-cycle-drift-test",
        SessionId(456),
        &[0x11, 0x22, 0x33, 0x44],
        1,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_normal_8_remaining_cycle_drift_before_later_completion() {
    run_guest_started_normal_8_later_completion_remaining_cycle_divergence_test(
        "emulation-session-three-machine-guest-start-normal-8-remaining-cycle-drift-test",
        SessionId(457),
        &[0x11, 0x22, 0x33],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_guest_started_normal_8_remaining_cycle_drift_before_later_completion() {
    run_guest_started_normal_8_later_completion_remaining_cycle_divergence_test(
        "emulation-session-four-machine-guest-start-normal-8-remaining-cycle-drift-test",
        SessionId(458),
        &[0x11, 0x22, 0x33, 0x44],
        3,
    );
}

#[test]
fn step_rejects_primary_guest_started_normal_8_transfer_cycle_count_reconfiguration_before_later_completion() {
    run_guest_started_normal_8_later_completion_cycle_count_mutation_test(
        "emulation-session-primary-guest-start-normal-8-cycle-count-reconfiguration-test",
        SessionId(302),
        &[0x11, 0x22],
        0,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_transfer_cycle_count_reconfiguration_before_later_completion() {
    run_guest_started_normal_8_later_completion_cycle_count_mutation_test(
        "emulation-session-second-machine-guest-start-normal-8-cycle-count-reconfiguration-test",
        SessionId(308),
        &[0x11, 0x22],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_transfer_cycle_count_reconfiguration_before_later_completion_in_three_machine_sessions() {
    run_guest_started_normal_8_later_completion_cycle_count_mutation_test(
        "emulation-session-second-machine-three-machine-guest-start-normal-8-cycle-count-reconfiguration-test",
        SessionId(437),
        &[0x11, 0x22, 0x33],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_transfer_cycle_count_reconfiguration_before_later_completion_in_four_machine_sessions() {
    run_guest_started_normal_8_later_completion_cycle_count_mutation_test(
        "emulation-session-second-machine-four-machine-guest-start-normal-8-cycle-count-reconfiguration-test",
        SessionId(438),
        &[0x11, 0x22, 0x33, 0x44],
        1,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_normal_8_transfer_cycle_count_reconfiguration_before_later_completion() {
    run_guest_started_normal_8_later_completion_cycle_count_mutation_test(
        "emulation-session-three-machine-guest-start-normal-8-cycle-count-reconfiguration-test",
        SessionId(285),
        &[0x11, 0x22, 0x33],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_guest_started_normal_8_transfer_cycle_count_reconfiguration_before_later_completion() {
    run_guest_started_normal_8_later_completion_cycle_count_mutation_test(
        "emulation-session-four-machine-guest-start-normal-8-cycle-count-reconfiguration-test",
        SessionId(286),
        &[0x11, 0x22, 0x33, 0x44],
        3,
    );
}

#[test]
fn step_rejects_primary_guest_started_normal_8_local_restart_before_later_completion() {
    run_guest_started_normal_8_later_completion_local_restart_test(
        "emulation-session-primary-guest-start-normal-8-restart-test",
        SessionId(297),
        &[0x11, 0x22],
        0,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_local_restart_before_later_completion() {
    run_guest_started_normal_8_later_completion_local_restart_test(
        "emulation-session-second-machine-guest-start-normal-8-restart-test",
        SessionId(298),
        &[0x11, 0x22],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_local_restart_before_later_completion_in_three_machine_sessions() {
    run_guest_started_normal_8_later_completion_local_restart_test(
        "emulation-session-second-machine-three-machine-guest-start-normal-8-restart-test",
        SessionId(439),
        &[0x11, 0x22, 0x33],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_local_restart_before_later_completion_in_four_machine_sessions() {
    run_guest_started_normal_8_later_completion_local_restart_test(
        "emulation-session-second-machine-four-machine-guest-start-normal-8-restart-test",
        SessionId(440),
        &[0x11, 0x22, 0x33, 0x44],
        1,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_normal_8_local_restart_before_later_completion() {
    run_guest_started_normal_8_later_completion_local_restart_test(
        "emulation-session-three-machine-guest-start-normal-8-restart-test",
        SessionId(287),
        &[0x11, 0x22, 0x33],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_guest_started_normal_8_local_restart_before_later_completion() {
    run_guest_started_normal_8_later_completion_local_restart_test(
        "emulation-session-four-machine-guest-start-normal-8-restart-test",
        SessionId(288),
        &[0x11, 0x22, 0x33, 0x44],
        3,
    );
}

#[test]
fn step_rejects_primary_guest_started_normal_8_mode_switch_before_later_completion() {
    run_guest_started_normal_8_later_completion_mode_switch_test(
        "emulation-session-primary-guest-start-normal-8-mode-switch-test",
        SessionId(303),
        &[0x11, 0x22],
        0,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_mode_switch_before_later_completion() {
    run_guest_started_normal_8_later_completion_mode_switch_test(
        "emulation-session-second-machine-guest-start-normal-8-mode-switch-test",
        SessionId(309),
        &[0x11, 0x22],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_mode_switch_before_later_completion_in_three_machine_sessions() {
    run_guest_started_normal_8_later_completion_mode_switch_test(
        "emulation-session-second-machine-three-machine-guest-start-normal-8-mode-switch-test",
        SessionId(441),
        &[0x11, 0x22, 0x33],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_mode_switch_before_later_completion_in_four_machine_sessions() {
    run_guest_started_normal_8_later_completion_mode_switch_test(
        "emulation-session-second-machine-four-machine-guest-start-normal-8-mode-switch-test",
        SessionId(442),
        &[0x11, 0x22, 0x33, 0x44],
        1,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_normal_8_mode_switch_before_later_completion() {
    run_guest_started_normal_8_later_completion_mode_switch_test(
        "emulation-session-three-machine-guest-start-normal-8-mode-switch-test",
        SessionId(289),
        &[0x11, 0x22, 0x33],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_guest_started_normal_8_mode_switch_before_later_completion() {
    run_guest_started_normal_8_later_completion_mode_switch_test(
        "emulation-session-four-machine-guest-start-normal-8-mode-switch-test",
        SessionId(290),
        &[0x11, 0x22, 0x33, 0x44],
        3,
    );
}
