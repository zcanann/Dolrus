use super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_tests::*;

#[test]
fn step_completes_guest_started_normal_32_transfers_on_a_later_session_owned_step() {
    run_guest_started_normal_32_later_completion_test(
        "emulation-session-guest-start-normal-32-later-completion-test",
        SessionId(271),
        &[0x1122_3344, 0x5566_7788],
    );
}

#[test]
fn step_completes_three_machine_guest_started_normal_32_transfers_on_a_later_session_owned_step() {
    run_guest_started_normal_32_later_completion_test(
        "emulation-session-three-machine-guest-start-normal-32-later-completion-test",
        SessionId(272),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
    );
}

#[test]
fn step_completes_four_machine_guest_started_normal_32_transfers_on_a_later_session_owned_step() {
    run_guest_started_normal_32_later_completion_test(
        "emulation-session-four-machine-guest-start-normal-32-later-completion-test",
        SessionId(273),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_guest_started_normal_32_serial_irqs() {
    run_guest_started_normal_32_serial_irq_timing_test(
        "emulation-session-guest-start-normal-32-serial-irq-timing-test",
        SessionId(393),
        &[0x1122_3344, 0x5566_7788],
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_three_machine_guest_started_normal_32_serial_irqs() {
    run_guest_started_normal_32_serial_irq_timing_test(
        "emulation-session-three-machine-guest-start-normal-32-serial-irq-timing-test",
        SessionId(394),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_four_machine_guest_started_normal_32_serial_irqs() {
    run_guest_started_normal_32_serial_irq_timing_test(
        "emulation-session-four-machine-guest-start-normal-32-serial-irq-timing-test",
        SessionId(395),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
    );
}

#[test]
fn step_rejects_fully_cleared_guest_started_normal_32_transfer_before_later_completion() {
    run_guest_started_normal_32_later_completion_full_disappearance_test(
        "emulation-session-guest-start-normal-32-full-disappearance-test",
        SessionId(274),
        &[0x1122_3344, 0x5566_7788],
    );
}

#[test]
fn step_rejects_fully_cleared_three_machine_guest_started_normal_32_transfer_before_later_completion() {
    run_guest_started_normal_32_later_completion_full_disappearance_test(
        "emulation-session-three-machine-guest-start-normal-32-full-disappearance-test",
        SessionId(275),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
    );
}

#[test]
fn step_rejects_fully_cleared_four_machine_guest_started_normal_32_transfer_before_later_completion() {
    run_guest_started_normal_32_later_completion_full_disappearance_test(
        "emulation-session-four-machine-guest-start-normal-32-full-disappearance-test",
        SessionId(276),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
    );
}

#[test]
fn step_rejects_second_machine_partial_guest_started_normal_32_transfer_disappearance_before_later_completion_in_three_machine_sessions() {
    run_guest_started_normal_32_later_completion_partial_disappearance_test(
        "emulation-session-second-machine-three-machine-guest-start-normal-32-partial-disappearance-test",
        SessionId(443),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
        1,
    );
}

#[test]
fn step_rejects_second_machine_partial_guest_started_normal_32_transfer_disappearance_before_later_completion_in_four_machine_sessions() {
    run_guest_started_normal_32_later_completion_partial_disappearance_test(
        "emulation-session-second-machine-four-machine-guest-start-normal-32-partial-disappearance-test",
        SessionId(444),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
        1,
    );
}

#[test]
fn step_rejects_third_machine_partial_guest_started_normal_32_transfer_disappearance_before_later_completion() {
    run_guest_started_normal_32_later_completion_partial_disappearance_test(
        "emulation-session-three-machine-guest-start-normal-32-partial-disappearance-test",
        SessionId(281),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_partial_guest_started_normal_32_transfer_disappearance_before_later_completion() {
    run_guest_started_normal_32_later_completion_partial_disappearance_test(
        "emulation-session-four-machine-guest-start-normal-32-partial-disappearance-test",
        SessionId(282),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
        3,
    );
}

#[test]
fn step_rejects_primary_guest_started_normal_32_send_data_mutation_before_later_completion() {
    run_guest_started_normal_32_later_completion_request_mutation_test(
        "emulation-session-primary-guest-start-normal-32-send-data-mutation-test",
        SessionId(304),
        &[0x1122_3344, 0x5566_7788],
        0,
        0x1234_5678,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_send_data_mutation_before_later_completion() {
    run_guest_started_normal_32_later_completion_request_mutation_test(
        "emulation-session-second-machine-guest-start-normal-32-send-data-mutation-test",
        SessionId(310),
        &[0x1122_3344, 0x5566_7788],
        1,
        0x1234_5678,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_send_data_mutation_before_later_completion_in_three_machine_sessions() {
    run_guest_started_normal_32_later_completion_request_mutation_test(
        "emulation-session-second-machine-three-machine-guest-start-normal-32-send-data-mutation-test",
        SessionId(445),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
        1,
        0x1234_5678,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_send_data_mutation_before_later_completion_in_four_machine_sessions() {
    run_guest_started_normal_32_later_completion_request_mutation_test(
        "emulation-session-second-machine-four-machine-guest-start-normal-32-send-data-mutation-test",
        SessionId(446),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
        1,
        0x1234_5678,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_normal_32_send_data_mutation_before_later_completion() {
    run_guest_started_normal_32_later_completion_request_mutation_test(
        "emulation-session-three-machine-guest-start-normal-32-send-data-mutation-test",
        SessionId(283),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
        2,
        0x1234_5678,
    );
}

#[test]
fn step_rejects_fourth_machine_guest_started_normal_32_send_data_mutation_before_later_completion() {
    run_guest_started_normal_32_later_completion_request_mutation_test(
        "emulation-session-four-machine-guest-start-normal-32-send-data-mutation-test",
        SessionId(284),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
        3,
        0x1234_5678,
    );
}

#[test]
fn step_rejects_primary_guest_started_normal_32_remaining_cycle_drift_before_later_completion() {
    run_guest_started_normal_32_later_completion_remaining_cycle_divergence_test(
        "emulation-session-primary-guest-start-normal-32-remaining-cycle-drift-test",
        SessionId(459),
        &[0x1122_3344, 0x5566_7788],
        0,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_remaining_cycle_drift_before_later_completion() {
    run_guest_started_normal_32_later_completion_remaining_cycle_divergence_test(
        "emulation-session-second-machine-guest-start-normal-32-remaining-cycle-drift-test",
        SessionId(460),
        &[0x1122_3344, 0x5566_7788],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_remaining_cycle_drift_before_later_completion_in_three_machine_sessions() {
    run_guest_started_normal_32_later_completion_remaining_cycle_divergence_test(
        "emulation-session-second-machine-three-machine-guest-start-normal-32-remaining-cycle-drift-test",
        SessionId(461),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_remaining_cycle_drift_before_later_completion_in_four_machine_sessions() {
    run_guest_started_normal_32_later_completion_remaining_cycle_divergence_test(
        "emulation-session-second-machine-four-machine-guest-start-normal-32-remaining-cycle-drift-test",
        SessionId(462),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
        1,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_normal_32_remaining_cycle_drift_before_later_completion() {
    run_guest_started_normal_32_later_completion_remaining_cycle_divergence_test(
        "emulation-session-three-machine-guest-start-normal-32-remaining-cycle-drift-test",
        SessionId(463),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_guest_started_normal_32_remaining_cycle_drift_before_later_completion() {
    run_guest_started_normal_32_later_completion_remaining_cycle_divergence_test(
        "emulation-session-four-machine-guest-start-normal-32-remaining-cycle-drift-test",
        SessionId(464),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
        3,
    );
}

#[test]
fn step_rejects_primary_guest_started_normal_32_transfer_cycle_count_reconfiguration_before_later_completion() {
    run_guest_started_normal_32_later_completion_cycle_count_mutation_test(
        "emulation-session-primary-guest-start-normal-32-cycle-count-reconfiguration-test",
        SessionId(305),
        &[0x1122_3344, 0x5566_7788],
        0,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_transfer_cycle_count_reconfiguration_before_later_completion() {
    run_guest_started_normal_32_later_completion_cycle_count_mutation_test(
        "emulation-session-second-machine-guest-start-normal-32-cycle-count-reconfiguration-test",
        SessionId(311),
        &[0x1122_3344, 0x5566_7788],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_transfer_cycle_count_reconfiguration_before_later_completion_in_three_machine_sessions() {
    run_guest_started_normal_32_later_completion_cycle_count_mutation_test(
        "emulation-session-second-machine-three-machine-guest-start-normal-32-cycle-count-reconfiguration-test",
        SessionId(447),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_transfer_cycle_count_reconfiguration_before_later_completion_in_four_machine_sessions() {
    run_guest_started_normal_32_later_completion_cycle_count_mutation_test(
        "emulation-session-second-machine-four-machine-guest-start-normal-32-cycle-count-reconfiguration-test",
        SessionId(448),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
        1,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_normal_32_transfer_cycle_count_reconfiguration_before_later_completion() {
    run_guest_started_normal_32_later_completion_cycle_count_mutation_test(
        "emulation-session-three-machine-guest-start-normal-32-cycle-count-reconfiguration-test",
        SessionId(291),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_guest_started_normal_32_transfer_cycle_count_reconfiguration_before_later_completion() {
    run_guest_started_normal_32_later_completion_cycle_count_mutation_test(
        "emulation-session-four-machine-guest-start-normal-32-cycle-count-reconfiguration-test",
        SessionId(292),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
        3,
    );
}

#[test]
fn step_rejects_primary_guest_started_normal_32_local_restart_before_later_completion() {
    run_guest_started_normal_32_later_completion_local_restart_test(
        "emulation-session-primary-guest-start-normal-32-restart-test",
        SessionId(299),
        &[0x1122_3344, 0x5566_7788],
        0,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_local_restart_before_later_completion() {
    run_guest_started_normal_32_later_completion_local_restart_test(
        "emulation-session-second-machine-guest-start-normal-32-restart-test",
        SessionId(300),
        &[0x1122_3344, 0x5566_7788],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_local_restart_before_later_completion_in_three_machine_sessions() {
    run_guest_started_normal_32_later_completion_local_restart_test(
        "emulation-session-second-machine-three-machine-guest-start-normal-32-restart-test",
        SessionId(449),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_local_restart_before_later_completion_in_four_machine_sessions() {
    run_guest_started_normal_32_later_completion_local_restart_test(
        "emulation-session-second-machine-four-machine-guest-start-normal-32-restart-test",
        SessionId(450),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
        1,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_normal_32_local_restart_before_later_completion() {
    run_guest_started_normal_32_later_completion_local_restart_test(
        "emulation-session-three-machine-guest-start-normal-32-restart-test",
        SessionId(293),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_guest_started_normal_32_local_restart_before_later_completion() {
    run_guest_started_normal_32_later_completion_local_restart_test(
        "emulation-session-four-machine-guest-start-normal-32-restart-test",
        SessionId(294),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
        3,
    );
}

#[test]
fn step_rejects_primary_guest_started_normal_32_mode_switch_before_later_completion() {
    run_guest_started_normal_32_later_completion_mode_switch_test(
        "emulation-session-primary-guest-start-normal-32-mode-switch-test",
        SessionId(306),
        &[0x1122_3344, 0x5566_7788],
        0,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_mode_switch_before_later_completion() {
    run_guest_started_normal_32_later_completion_mode_switch_test(
        "emulation-session-second-machine-guest-start-normal-32-mode-switch-test",
        SessionId(312),
        &[0x1122_3344, 0x5566_7788],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_mode_switch_before_later_completion_in_three_machine_sessions() {
    run_guest_started_normal_32_later_completion_mode_switch_test(
        "emulation-session-second-machine-three-machine-guest-start-normal-32-mode-switch-test",
        SessionId(451),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_mode_switch_before_later_completion_in_four_machine_sessions() {
    run_guest_started_normal_32_later_completion_mode_switch_test(
        "emulation-session-second-machine-four-machine-guest-start-normal-32-mode-switch-test",
        SessionId(452),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
        1,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_normal_32_mode_switch_before_later_completion() {
    run_guest_started_normal_32_later_completion_mode_switch_test(
        "emulation-session-three-machine-guest-start-normal-32-mode-switch-test",
        SessionId(295),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_guest_started_normal_32_mode_switch_before_later_completion() {
    run_guest_started_normal_32_later_completion_mode_switch_test(
        "emulation-session-four-machine-guest-start-normal-32-mode-switch-test",
        SessionId(296),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
        3,
    );
}
