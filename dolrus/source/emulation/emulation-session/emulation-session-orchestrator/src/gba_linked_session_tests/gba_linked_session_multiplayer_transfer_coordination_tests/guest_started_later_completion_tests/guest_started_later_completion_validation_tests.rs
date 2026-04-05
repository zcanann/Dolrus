use super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_test_common::*;

#[test]
fn step_rejects_primary_machine_send_data_mutation_before_guest_started_later_completion() {
    run_guest_started_multiplayer_send_data_mutation_validation_test(
        "emulation-session-primary-guest-start-multiplayer-send-data-mutation-test",
        SessionId(313),
        &[0x1111, 0x2222],
        0,
        0x3333,
    );
}

#[test]
fn step_rejects_second_machine_send_data_mutation_before_guest_started_later_completion() {
    run_guest_started_multiplayer_send_data_mutation_validation_test(
        "emulation-session-second-machine-guest-start-multiplayer-send-data-mutation-test",
        SessionId(314),
        &[0x1111, 0x2222],
        1,
        0x3333,
    );
}

#[test]
fn step_rejects_second_machine_send_data_mutation_before_guest_started_later_completion_in_three_machine_sessions() {
    run_guest_started_multiplayer_send_data_mutation_validation_test(
        "emulation-session-second-machine-three-machine-guest-start-multiplayer-send-data-mutation-test",
        SessionId(421),
        &[0x1111, 0x2222, 0x3333],
        1,
        0x4444,
    );
}

#[test]
fn step_rejects_second_machine_send_data_mutation_before_guest_started_later_completion_in_four_machine_sessions() {
    run_guest_started_multiplayer_send_data_mutation_validation_test(
        "emulation-session-second-machine-four-machine-guest-start-multiplayer-send-data-mutation-test",
        SessionId(422),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
        0x5555,
    );
}

#[test]
fn step_rejects_third_machine_send_data_mutation_before_guest_started_later_completion() {
    run_guest_started_multiplayer_send_data_mutation_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-send-data-mutation-test",
        SessionId(390),
        &[0x1111, 0x2222, 0x3333],
        2,
        0x4444,
    );
}

#[test]
fn step_rejects_fourth_machine_send_data_mutation_before_guest_started_later_completion() {
    run_guest_started_multiplayer_send_data_mutation_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-send-data-mutation-test",
        SessionId(391),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
        0x5555,
    );
}

#[test]
fn step_rejects_primary_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion() {
    run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test(
        "emulation-session-primary-guest-start-multiplayer-cycle-count-reconfiguration-test",
        SessionId(315),
        &[0x1111, 0x2222],
        0,
    );
}

#[test]
fn step_rejects_second_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion() {
    run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test(
        "emulation-session-second-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        SessionId(316),
        &[0x1111, 0x2222],
        1,
    );
}

#[test]
fn step_rejects_second_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion_in_three_machine_sessions() {
    run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test(
        "emulation-session-second-machine-three-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        SessionId(423),
        &[0x1111, 0x2222, 0x3333],
        1,
    );
}

#[test]
fn step_rejects_second_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion_in_four_machine_sessions() {
    run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test(
        "emulation-session-second-machine-four-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        SessionId(424),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_third_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion() {
    run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        SessionId(392),
        &[0x1111, 0x2222, 0x3333],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion() {
    run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        SessionId(393),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
    );
}

#[test]
fn step_rejects_primary_machine_multiplayer_ready_state_drift_before_guest_started_later_completion() {
    run_guest_started_multiplayer_ready_state_drift_validation_test(
        "emulation-session-primary-guest-start-multiplayer-ready-state-drift-test",
        SessionId(317),
        &[0x1111, 0x2222],
        0,
    );
}

#[test]
fn step_rejects_second_machine_multiplayer_ready_state_drift_before_guest_started_later_completion() {
    run_guest_started_multiplayer_ready_state_drift_validation_test(
        "emulation-session-second-machine-guest-start-multiplayer-ready-state-drift-test",
        SessionId(318),
        &[0x1111, 0x2222],
        1,
    );
}

#[test]
fn step_rejects_second_machine_multiplayer_ready_state_drift_before_guest_started_later_completion_in_three_machine_sessions() {
    run_guest_started_multiplayer_ready_state_drift_validation_test(
        "emulation-session-second-machine-three-machine-guest-start-multiplayer-ready-state-drift-test",
        SessionId(425),
        &[0x1111, 0x2222, 0x3333],
        1,
    );
}

#[test]
fn step_rejects_second_machine_multiplayer_ready_state_drift_before_guest_started_later_completion_in_four_machine_sessions() {
    run_guest_started_multiplayer_ready_state_drift_validation_test(
        "emulation-session-second-machine-four-machine-guest-start-multiplayer-ready-state-drift-test",
        SessionId(426),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_third_machine_multiplayer_ready_state_drift_before_guest_started_later_completion() {
    run_guest_started_multiplayer_ready_state_drift_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-ready-state-drift-test",
        SessionId(394),
        &[0x1111, 0x2222, 0x3333],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_multiplayer_ready_state_drift_before_guest_started_later_completion() {
    run_guest_started_multiplayer_ready_state_drift_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-ready-state-drift-test",
        SessionId(395),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
    );
}

#[test]
fn step_rejects_primary_machine_locally_restarted_transfer_before_guest_started_later_completion() {
    run_guest_started_multiplayer_local_restart_validation_test(
        "emulation-session-primary-guest-start-multiplayer-restart-test",
        SessionId(319),
        &[0x1111, 0x2222],
        0,
    );
}

#[test]
fn step_rejects_second_machine_locally_restarted_transfer_before_guest_started_later_completion() {
    run_guest_started_multiplayer_local_restart_validation_test(
        "emulation-session-second-machine-guest-start-multiplayer-restart-test",
        SessionId(320),
        &[0x1111, 0x2222],
        1,
    );
}

#[test]
fn step_rejects_second_machine_locally_restarted_transfer_before_guest_started_later_completion_in_three_machine_sessions() {
    run_guest_started_multiplayer_local_restart_validation_test(
        "emulation-session-second-machine-three-machine-guest-start-multiplayer-restart-test",
        SessionId(427),
        &[0x1111, 0x2222, 0x3333],
        1,
    );
}

#[test]
fn step_rejects_second_machine_locally_restarted_transfer_before_guest_started_later_completion_in_four_machine_sessions() {
    run_guest_started_multiplayer_local_restart_validation_test(
        "emulation-session-second-machine-four-machine-guest-start-multiplayer-restart-test",
        SessionId(428),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_third_machine_locally_restarted_transfer_before_guest_started_later_completion() {
    run_guest_started_multiplayer_local_restart_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-restart-test",
        SessionId(396),
        &[0x1111, 0x2222, 0x3333],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_transfer_before_guest_started_later_completion() {
    run_guest_started_multiplayer_local_restart_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-restart-test",
        SessionId(397),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
    );
}

#[test]
fn step_rejects_primary_machine_mode_switch_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_mode_switch_test(
        "emulation-session-primary-guest-start-multiplayer-mode-switch-test",
        SessionId(321),
        &[0x1111, 0x2222],
        0,
    );
}

#[test]
fn step_rejects_second_machine_mode_switch_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_mode_switch_test(
        "emulation-session-second-machine-guest-start-multiplayer-mode-switch-test",
        SessionId(322),
        &[0x1111, 0x2222],
        1,
    );
}

#[test]
fn step_rejects_second_machine_mode_switch_before_guest_started_later_completion_in_three_machine_sessions() {
    run_guest_started_multiplayer_later_completion_mode_switch_test(
        "emulation-session-second-machine-three-machine-guest-start-multiplayer-mode-switch-test",
        SessionId(429),
        &[0x1111, 0x2222, 0x3333],
        1,
    );
}

#[test]
fn step_rejects_second_machine_mode_switch_before_guest_started_later_completion_in_four_machine_sessions() {
    run_guest_started_multiplayer_later_completion_mode_switch_test(
        "emulation-session-second-machine-four-machine-guest-start-multiplayer-mode-switch-test",
        SessionId(430),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_third_machine_mode_switch_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_mode_switch_test(
        "emulation-session-three-machine-guest-start-multiplayer-mode-switch-test",
        SessionId(398),
        &[0x1111, 0x2222, 0x3333],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_mode_switch_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_mode_switch_test(
        "emulation-session-four-machine-guest-start-multiplayer-mode-switch-test",
        SessionId(399),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
    );
}

#[test]
fn step_rejects_primary_machine_partial_transfer_disappearance_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
        "emulation-session-primary-guest-start-multiplayer-partial-disappearance-test",
        SessionId(323),
        &[0x1111, 0x2222],
        0,
        [0x1111, 0x2222, 0xFFFF, 0xFFFF],
    );
}

#[test]
fn step_rejects_second_machine_partial_transfer_disappearance_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
        "emulation-session-second-machine-guest-start-multiplayer-partial-disappearance-test",
        SessionId(324),
        &[0x1111, 0x2222],
        1,
        [0x1111, 0x2222, 0xFFFF, 0xFFFF],
    );
}

#[test]
fn step_rejects_second_machine_partial_transfer_disappearance_before_guest_started_later_completion_in_three_machine_sessions() {
    run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
        "emulation-session-second-machine-three-machine-guest-start-multiplayer-partial-disappearance-test",
        SessionId(431),
        &[0x1111, 0x2222, 0x3333],
        1,
        [0x1111, 0x2222, 0x3333, 0xFFFF],
    );
}

#[test]
fn step_rejects_second_machine_partial_transfer_disappearance_before_guest_started_later_completion_in_four_machine_sessions() {
    run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
        "emulation-session-second-machine-four-machine-guest-start-multiplayer-partial-disappearance-test",
        SessionId(432),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
        [0x1111, 0x2222, 0x3333, 0x4444],
    );
}

#[test]
fn step_rejects_third_machine_partial_transfer_disappearance_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
        "emulation-session-three-machine-guest-start-multiplayer-partial-disappearance-test",
        SessionId(400),
        &[0x1111, 0x2222, 0x3333],
        2,
        [0x1111, 0x2222, 0x3333, 0xFFFF],
    );
}

#[test]
fn step_rejects_fourth_machine_partial_transfer_disappearance_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
        "emulation-session-four-machine-guest-start-multiplayer-partial-disappearance-test",
        SessionId(401),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
        [0x1111, 0x2222, 0x3333, 0x4444],
    );
}

#[test]
fn step_rejects_fully_cleared_guest_started_multiplayer_transfer_before_later_completion() {
    run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test(
        "emulation-session-guest-start-multiplayer-full-disappearance-test",
        SessionId(325),
        &[0x1111, 0x2222],
        [0x1111, 0x2222, 0xFFFF, 0xFFFF],
    );
}

#[test]
fn step_rejects_fully_cleared_three_machine_guest_started_multiplayer_transfer_before_later_completion() {
    run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test(
        "emulation-session-three-machine-guest-start-multiplayer-full-disappearance-test",
        SessionId(402),
        &[0x1111, 0x2222, 0x3333],
        [0x1111, 0x2222, 0x3333, 0xFFFF],
    );
}

#[test]
fn step_rejects_fully_cleared_four_machine_guest_started_multiplayer_transfer_before_later_completion() {
    run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test(
        "emulation-session-four-machine-guest-start-multiplayer-full-disappearance-test",
        SessionId(403),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        [0x1111, 0x2222, 0x3333, 0x4444],
    );
}

fn run_guest_started_multiplayer_send_data_mutation_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    mutated_send_data: u16,
) {
    run_guest_started_multiplayer_later_completion_validation_test(
        thread_name,
        session_id,
        send_data_values,
        move |session| {
            build_guest_started_multiplayer_request_mutation_error_message(session, mutated_machine_index, |session| {
                session
                    .write_serial_multiplayer_send_data(mutated_machine_index, mutated_send_data)
                    .unwrap();
            })
        },
        move |session| {
            assert_eq!(
                session
                    .machine(mutated_machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_send_data(),
                mutated_send_data
            );
        },
    );
}

fn run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
) {
    run_guest_started_multiplayer_later_completion_validation_test(
        thread_name,
        session_id,
        send_data_values,
        move |session| build_guest_started_multiplayer_transfer_cycle_count_mutation_error_message(session, mutated_machine_index, 0x2003),
        move |session| {
            let mutated_machine_state = session
                .machine(mutated_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap();
            let configured_transfer_cycle_count = mutated_machine_state.configured_transfer_cycle_count().unwrap();

            assert_eq!(
                active_multiplayer_cycle_count(session.machine(mutated_machine_index).unwrap()),
                active_multiplayer_cycle_count(session.machine(0).unwrap())
            );
            assert_ne!(
                configured_transfer_cycle_count,
                active_multiplayer_cycle_count(session.machine(mutated_machine_index).unwrap())
            );
        },
    );
}

fn run_guest_started_multiplayer_ready_state_drift_validation_test(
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
        move |session| build_guest_started_multiplayer_ready_state_mutation_error_message(session, mutated_machine_index, false),
        move |session| {
            for machine_index in 0..machine_count {
                let multiplayer_ready = session
                    .machine(machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_ready();

                if machine_index == mutated_machine_index {
                    assert!(!multiplayer_ready);
                    continue;
                }

                assert!(multiplayer_ready);
            }
        },
    );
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
