use super::super::super::super::gba_linked_session_test_support::*;
use super::super::guest_started_later_completion_test_common::*;
use super::super::guest_started_later_completion_test_matrix::*;
use super::shared::*;

generate_guest_started_multiplayer_later_completion_tests! {
    step_rejects_primary_machine_remaining_cycle_divergence_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_remaining_cycle_divergence_validation_test,
        thread_name: "emulation-session-primary-guest-start-multiplayer-remaining-cycle-divergence-test",
        session_id: SessionId(447),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (0),
    },
    step_rejects_second_machine_remaining_cycle_divergence_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_remaining_cycle_divergence_validation_test,
        thread_name: "emulation-session-second-machine-guest-start-multiplayer-remaining-cycle-divergence-test",
        session_id: SessionId(448),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_second_machine_remaining_cycle_divergence_before_guest_started_later_completion_in_three_machine_sessions => {
        runner: run_guest_started_multiplayer_remaining_cycle_divergence_validation_test,
        thread_name: "emulation-session-second-machine-three-machine-guest-start-multiplayer-remaining-cycle-divergence-test",
        session_id: SessionId(449),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_second_machine_remaining_cycle_divergence_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_remaining_cycle_divergence_validation_test,
        thread_name: "emulation-session-second-machine-four-machine-guest-start-multiplayer-remaining-cycle-divergence-test",
        session_id: SessionId(450),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_third_machine_remaining_cycle_divergence_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_remaining_cycle_divergence_validation_test,
        thread_name: "emulation-session-third-machine-four-machine-guest-start-multiplayer-remaining-cycle-divergence-test",
        session_id: SessionId(453),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (2),
    },
    step_rejects_third_machine_remaining_cycle_divergence_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_remaining_cycle_divergence_validation_test,
        thread_name: "emulation-session-third-machine-guest-start-multiplayer-remaining-cycle-divergence-test",
        session_id: SessionId(451),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (2),
    },
    step_rejects_fourth_machine_remaining_cycle_divergence_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_remaining_cycle_divergence_validation_test,
        thread_name: "emulation-session-fourth-machine-guest-start-multiplayer-remaining-cycle-divergence-test",
        session_id: SessionId(452),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (3),
    },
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
    step_rejects_third_machine_send_data_mutation_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_send_data_mutation_validation_test,
        thread_name: "emulation-session-third-machine-four-machine-guest-start-multiplayer-send-data-mutation-test",
        session_id: SessionId(454),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (2, 0x5555),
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
    step_rejects_third_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_transfer_cycle_count_reconfiguration_validation_test,
        thread_name: "emulation-session-third-machine-four-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        session_id: SessionId(455),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (2),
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
    step_rejects_primary_machine_duplicate_multiplayer_device_id_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_duplicate_device_id_validation_test,
        thread_name: "emulation-session-primary-guest-start-multiplayer-duplicate-device-id-test",
        session_id: SessionId(437),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (0, 1),
    },
    step_rejects_second_machine_duplicate_multiplayer_device_id_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_duplicate_device_id_validation_test,
        thread_name: "emulation-session-second-machine-guest-start-multiplayer-duplicate-device-id-test",
        session_id: SessionId(438),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (1, 0),
    },
    step_rejects_second_machine_duplicate_multiplayer_device_id_before_guest_started_later_completion_in_three_machine_sessions => {
        runner: run_guest_started_multiplayer_duplicate_device_id_validation_test,
        thread_name: "emulation-session-second-machine-three-machine-guest-start-multiplayer-duplicate-device-id-test",
        session_id: SessionId(439),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (1, 0),
    },
    step_rejects_second_machine_duplicate_multiplayer_device_id_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_duplicate_device_id_validation_test,
        thread_name: "emulation-session-second-machine-four-machine-guest-start-multiplayer-duplicate-device-id-test",
        session_id: SessionId(440),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (1, 0),
    },
    step_rejects_third_machine_duplicate_multiplayer_device_id_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_duplicate_device_id_validation_test,
        thread_name: "emulation-session-third-machine-four-machine-guest-start-multiplayer-duplicate-device-id-test",
        session_id: SessionId(456),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (2, 1),
    },
    step_rejects_third_machine_duplicate_multiplayer_device_id_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_duplicate_device_id_validation_test,
        thread_name: "emulation-session-third-machine-guest-start-multiplayer-duplicate-device-id-test",
        session_id: SessionId(441),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (2, 1),
    },
    step_rejects_fourth_machine_duplicate_multiplayer_device_id_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_duplicate_device_id_validation_test,
        thread_name: "emulation-session-fourth-machine-guest-start-multiplayer-duplicate-device-id-test",
        session_id: SessionId(442),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (3, 2),
    },
    step_rejects_primary_machine_out_of_range_multiplayer_device_id_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_out_of_range_device_id_validation_test,
        thread_name: "emulation-session-primary-guest-start-multiplayer-out-of-range-device-id-test",
        session_id: SessionId(443),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (0, 2),
    },
    step_rejects_second_machine_out_of_range_multiplayer_device_id_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_out_of_range_device_id_validation_test,
        thread_name: "emulation-session-second-machine-guest-start-multiplayer-out-of-range-device-id-test",
        session_id: SessionId(444),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (1, 2),
    },
    step_rejects_second_machine_out_of_range_multiplayer_device_id_before_guest_started_later_completion_in_three_machine_sessions => {
        runner: run_guest_started_multiplayer_out_of_range_device_id_validation_test,
        thread_name: "emulation-session-second-machine-three-machine-guest-start-multiplayer-out-of-range-device-id-test",
        session_id: SessionId(445),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (1, 3),
    },
    step_rejects_third_machine_out_of_range_multiplayer_device_id_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_out_of_range_device_id_validation_test,
        thread_name: "emulation-session-third-machine-guest-start-multiplayer-out-of-range-device-id-test",
        session_id: SessionId(446),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (2, 3),
    },
    step_rejects_primary_machine_connected_device_count_drift_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_connected_device_count_drift_validation_test,
        thread_name: "emulation-session-primary-guest-start-multiplayer-connected-count-drift-test",
        session_id: SessionId(431),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (0),
    },
    step_rejects_second_machine_connected_device_count_drift_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_connected_device_count_drift_validation_test,
        thread_name: "emulation-session-second-machine-guest-start-multiplayer-connected-count-drift-test",
        session_id: SessionId(432),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_second_machine_connected_device_count_drift_before_guest_started_later_completion_in_three_machine_sessions => {
        runner: run_guest_started_multiplayer_connected_device_count_drift_validation_test,
        thread_name: "emulation-session-second-machine-three-machine-guest-start-multiplayer-connected-count-drift-test",
        session_id: SessionId(433),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_second_machine_connected_device_count_drift_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_connected_device_count_drift_validation_test,
        thread_name: "emulation-session-second-machine-four-machine-guest-start-multiplayer-connected-count-drift-test",
        session_id: SessionId(434),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (1),
    },
    step_rejects_third_machine_connected_device_count_drift_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_connected_device_count_drift_validation_test,
        thread_name: "emulation-session-third-machine-four-machine-guest-start-multiplayer-connected-count-drift-test",
        session_id: SessionId(457),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (2),
    },
    step_rejects_third_machine_connected_device_count_drift_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_connected_device_count_drift_validation_test,
        thread_name: "emulation-session-three-machine-guest-start-multiplayer-connected-count-drift-test",
        session_id: SessionId(435),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        extra_args: (2),
    },
    step_rejects_fourth_machine_connected_device_count_drift_before_guest_started_later_completion => {
        runner: run_guest_started_multiplayer_connected_device_count_drift_validation_test,
        thread_name: "emulation-session-four-machine-guest-start-multiplayer-connected-count-drift-test",
        session_id: SessionId(436),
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
    step_rejects_third_machine_multiplayer_ready_state_drift_before_guest_started_later_completion_in_four_machine_sessions => {
        runner: run_guest_started_multiplayer_ready_state_drift_validation_test,
        thread_name: "emulation-session-third-machine-four-machine-guest-start-multiplayer-ready-state-drift-test",
        session_id: SessionId(458),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        extra_args: (2),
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

fn run_guest_started_multiplayer_remaining_cycle_divergence_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    diverged_machine_index: usize,
) {
    let machine_count = send_data_values.len();

    run_guest_started_multiplayer_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_cycle_count, _| {
            let expected_error_message = build_guest_started_multiplayer_request_mutation_error_message(session, diverged_machine_index, |session| {
                assert!(
                    !session
                        .advance_serial_transfer_cycles(diverged_machine_index, 1)
                        .unwrap()
                );
            });

            let completion_error = session.step(coordinated_transfer_cycle_count + 3).unwrap_err();

            assert_eq!(completion_error.message(), expected_error_message);
            for machine_index in 0..machine_count {
                let expected_machine_remaining_cycle_count = if machine_index == diverged_machine_index {
                    coordinated_transfer_cycle_count - 1
                } else {
                    coordinated_transfer_cycle_count
                };

                assert_eq!(
                    active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
                    expected_machine_remaining_cycle_count
                );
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

fn run_guest_started_multiplayer_duplicate_device_id_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    duplicated_device_id: u8,
) {
    run_guest_started_multiplayer_later_completion_validation_test(
        thread_name,
        session_id,
        send_data_values,
        move |session| {
            assert_eq!(
                session
                    .set_serial_multiplayer_device_id(mutated_machine_index, duplicated_device_id)
                    .unwrap(),
                duplicated_device_id
            );

            format!(
                "gba linked session observed duplicate multiplayer device id {duplicated_device_id} while validating session-owned multiplayer transfer state"
            )
        },
        move |session| {
            let mutated_machine_state = session
                .machine(mutated_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap();

            assert_eq!(mutated_machine_state.multiplayer_device_id(), duplicated_device_id);
            assert_eq!(
                active_multiplayer_cycle_count(session.machine(mutated_machine_index).unwrap()),
                active_multiplayer_cycle_count(session.machine(0).unwrap())
            );
        },
    );
}

fn run_guest_started_multiplayer_out_of_range_device_id_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    out_of_range_device_id: u8,
) {
    let machine_count = send_data_values.len();

    run_guest_started_multiplayer_later_completion_validation_test(
        thread_name,
        session_id,
        send_data_values,
        move |session| {
            assert_eq!(
                session
                    .set_serial_multiplayer_device_id(mutated_machine_index, out_of_range_device_id)
                    .unwrap(),
                out_of_range_device_id
            );

            format!(
                "gba linked session observed multiplayer device id {out_of_range_device_id} outside the {machine_count} attached machines while validating session-owned multiplayer transfer state"
            )
        },
        move |session| {
            let mutated_machine_state = session
                .machine(mutated_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap();

            assert_eq!(mutated_machine_state.multiplayer_device_id(), out_of_range_device_id);
            assert_eq!(
                active_multiplayer_cycle_count(session.machine(mutated_machine_index).unwrap()),
                active_multiplayer_cycle_count(session.machine(0).unwrap())
            );
        },
    );
}

fn run_guest_started_multiplayer_connected_device_count_drift_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
) {
    let machine_count = send_data_values.len();
    let expected_connected_device_count = (machine_count - 1) as u8;
    let drifted_connected_device_count = expected_connected_device_count - 1;

    run_guest_started_multiplayer_later_completion_validation_test(
        thread_name,
        session_id,
        send_data_values,
        move |session| {
            session
                .set_serial_connected_device_count(mutated_machine_index, drifted_connected_device_count)
                .unwrap();

            format!(
                "gba linked session expected connected device count {expected_connected_device_count} for {machine_count} attached machines while validating session-owned multiplayer transfer state, but machine {mutated_machine_index} reported {drifted_connected_device_count}"
            )
        },
        move |session| {
            let mutated_machine_state = session
                .machine(mutated_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap();

            assert_eq!(mutated_machine_state.connected_device_count(), drifted_connected_device_count);
            assert_eq!(
                active_multiplayer_cycle_count(session.machine(mutated_machine_index).unwrap()),
                active_multiplayer_cycle_count(session.machine(0).unwrap())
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
