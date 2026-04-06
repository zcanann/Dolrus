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
    step_rejects_primary_machine_send_data_mutation_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-primary-guest-start-multiplayer-send-data-mutation-test",
        session_id: SessionId(313),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (0, 0x3333),
    },
    step_rejects_second_machine_send_data_mutation_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-second-machine-guest-start-multiplayer-send-data-mutation-test",
        session_id: SessionId(314),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (1, 0x3333),
    },
    step_rejects_second_machine_send_data_mutation_before_guest_started_later_completion_in_three_machine_sessions => {
        runner: run_guest_started_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-second-machine-three-machine-guest-start-multiplayer-send-data-mutation-test",
        session_id: SessionId(421),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (1, 0x4444),
    },
    step_rejects_second_machine_send_data_mutation_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-second-machine-four-machine-guest-start-multiplayer-send-data-mutation-test",
        session_id: SessionId(422),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (1, 0x5555),
    },
    step_rejects_third_machine_send_data_mutation_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-three-machine-guest-start-multiplayer-send-data-mutation-test",
        session_id: SessionId(390),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (2, 0x4444),
    },
    step_rejects_fourth_machine_send_data_mutation_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-four-machine-guest-start-multiplayer-send-data-mutation-test",
        session_id: SessionId(391),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (3, 0x5555),
    },
    step_rejects_primary_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test,
        thread_name: "emulation-session-primary-guest-start-multiplayer-cycle-count-reconfiguration-test",
        session_id: SessionId(315),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (0),
    },
    step_rejects_second_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test,
        thread_name: "emulation-session-second-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        session_id: SessionId(316),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_second_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion_in_three_machine_sessions => {
        runner: run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test,
        thread_name: "emulation-session-second-machine-three-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        session_id: SessionId(423),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_second_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test,
        thread_name: "emulation-session-second-machine-four-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        session_id: SessionId(424),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_third_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test,
        thread_name: "emulation-session-three-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        session_id: SessionId(392),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (2),
    },
    step_rejects_fourth_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test,
        thread_name: "emulation-session-four-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        session_id: SessionId(393),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (3),
    },
    step_rejects_primary_machine_multiplayer_ready_state_drift_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_ready_state_drift_validation_test,
        thread_name: "emulation-session-primary-guest-start-multiplayer-ready-state-drift-test",
        session_id: SessionId(317),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (0),
    },
    step_rejects_second_machine_multiplayer_ready_state_drift_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_ready_state_drift_validation_test,
        thread_name: "emulation-session-second-machine-guest-start-multiplayer-ready-state-drift-test",
        session_id: SessionId(318),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_second_machine_multiplayer_ready_state_drift_before_guest_started_later_completion_in_three_machine_sessions => {
        runner: run_guest_started_multiplayer_ready_state_drift_validation_test,
        thread_name: "emulation-session-second-machine-three-machine-guest-start-multiplayer-ready-state-drift-test",
        session_id: SessionId(425),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_second_machine_multiplayer_ready_state_drift_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_ready_state_drift_validation_test,
        thread_name: "emulation-session-second-machine-four-machine-guest-start-multiplayer-ready-state-drift-test",
        session_id: SessionId(426),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_third_machine_multiplayer_ready_state_drift_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_ready_state_drift_validation_test,
        thread_name: "emulation-session-three-machine-guest-start-multiplayer-ready-state-drift-test",
        session_id: SessionId(394),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (2),
    },
    step_rejects_fourth_machine_multiplayer_ready_state_drift_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_ready_state_drift_validation_test,
        thread_name: "emulation-session-four-machine-guest-start-multiplayer-ready-state-drift-test",
        session_id: SessionId(395),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (3),
    },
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
