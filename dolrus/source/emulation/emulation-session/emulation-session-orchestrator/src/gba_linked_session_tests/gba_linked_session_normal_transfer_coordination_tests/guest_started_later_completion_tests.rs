use super::super::gba_linked_session_test_support::*;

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

fn run_guest_started_normal_8_later_completion_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
) {
    let expected_received_values = build_expected_normal_8_received_values(send_data_values);

    run_guest_started_normal_8_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            let completion_step_outcome = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap();

            assert_eq!(completion_step_outcome.machine_step_outcomes().len(), machine_count);
            assert!(
                !completion_step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
            );
            assert!(
                completion_step_outcome
                    .normal_link_step_outcome()
                    .completed_transfer()
            );
            assert_eq!(
                completion_step_outcome
                    .normal_link_step_outcome()
                    .completed_transfer_mode(),
                Some(GbaSerialMode::Normal8)
            );
            assert_eq!(
                completion_step_outcome
                    .normal_link_step_outcome()
                    .completed_transfer_post_event_cycle_count(),
                Some(3)
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    completion_step_outcome
                        .machine_step_outcome(machine_index)
                        .unwrap()
                        .serial_step_outcome()
                        .transfer_ready_post_event_cycle_count(),
                    Some(3)
                );
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .serial_port_state()
                        .unwrap()
                        .normal_8_data(),
                    expected_received_values[machine_index]
                );
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap(),
                    None
                );
            }
        },
    );
}

fn run_guest_started_normal_8_later_completion_full_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
) {
    let expected_received_values = build_expected_normal_8_received_values(send_data_values);

    run_guest_started_normal_8_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            for machine_index in 0..machine_count {
                session
                    .finish_serial_transfer(
                        machine_index,
                        emulation_gba_serial::GbaSerialTransferCompletion::Normal8 {
                            received_value: expected_received_values[machine_index],
                        },
                        None,
                    )
                    .unwrap();
            }

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                "gba linked session observed an in-flight Normal8 transfer disappear before the session owner completed it"
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap(),
                    None
                );
            }
        },
    );
}

fn run_guest_started_normal_8_later_completion_partial_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    disappearing_machine_index: usize,
) {
    let expected_received_values = build_expected_normal_8_received_values(send_data_values);

    run_guest_started_normal_8_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            session
                .finish_serial_transfer(
                    disappearing_machine_index,
                    emulation_gba_serial::GbaSerialTransferCompletion::Normal8 {
                        received_value: expected_received_values[disappearing_machine_index],
                    },
                    None,
                )
                .unwrap();

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed only {} of {} attached machines still reporting an in-flight Normal8 transfer before the session owner completed it",
                    machine_count - 1,
                    machine_count
                )
            );
            for machine_index in 0..machine_count {
                let active_transfer = session
                    .machine(machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap();

                if machine_index == disappearing_machine_index {
                    assert_eq!(active_transfer, None);
                    continue;
                }

                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
                    coordinated_transfer_remaining_cycle_count
                );
                assert!(active_transfer.is_some());
            }
        },
    );
}

fn run_guest_started_normal_8_later_completion_request_mutation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    mutated_machine_index: usize,
    mutated_send_data: u8,
) {
    run_guest_started_normal_8_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            let expected_request = session
                .machine(mutated_machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .unwrap();

            session
                .write_serial_normal_8_data(mutated_machine_index, mutated_send_data)
                .unwrap();

            let current_request = session
                .machine(mutated_machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .unwrap();

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed machine {mutated_machine_index} mutate its in-flight Normal8 transfer from {:?} to {:?} before the session owner completed it",
                    expected_request, current_request
                )
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
                    coordinated_transfer_remaining_cycle_count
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
            assert_eq!(
                session
                    .machine(mutated_machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .normal_8_data(),
                mutated_send_data
            );
        },
    );
}

fn run_guest_started_normal_8_later_completion_cycle_count_mutation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    mutated_machine_index: usize,
) {
    run_guest_started_normal_8_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            let initial_machine_state = session
                .machine(mutated_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap();
            let expected_configured_transfer_cycle_count = initial_machine_state.configured_transfer_cycle_count().unwrap();
            let expected_transfer_generation = initial_machine_state.active_transfer_generation().unwrap();
            let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(mutated_machine_index).unwrap(), GbaSerialMode::Normal8);
            let reconfigured_control_value = if mutated_machine_index == 0 { 0x4080 } else { 0x4082 };

            session
                .write_serial_control(mutated_machine_index, reconfigured_control_value)
                .unwrap();

            let reconfigured_machine_state = session
                .machine(mutated_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap();
            let mutated_transfer_cycle_count = reconfigured_machine_state
                .configured_transfer_cycle_count()
                .unwrap();

            assert_eq!(reconfigured_machine_state.active_transfer_generation(), Some(expected_transfer_generation));
            assert_eq!(
                active_normal_cycle_count(session.machine(mutated_machine_index).unwrap(), GbaSerialMode::Normal8),
                expected_active_transfer_cycle_count
            );
            assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed machine {mutated_machine_index} mutate its in-flight Normal8 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
                )
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
                    coordinated_transfer_remaining_cycle_count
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
            assert_eq!(
                active_normal_cycle_count(session.machine(mutated_machine_index).unwrap(), GbaSerialMode::Normal8),
                expected_active_transfer_cycle_count
            );
            assert_eq!(
                session
                    .machine(mutated_machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .configured_transfer_cycle_count(),
                Some(mutated_transfer_cycle_count)
            );
        },
    );
}

fn run_guest_started_normal_8_later_completion_local_restart_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    restarted_machine_index: usize,
) {
    run_guest_started_normal_8_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            let initial_transfer_generation = session
                .machine(restarted_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .active_transfer_generation()
                .unwrap();

            session
                .write_serial_control(restarted_machine_index, 0x4000)
                .unwrap();
            session
                .write_serial_control(restarted_machine_index, 0x4082)
                .unwrap();

            let restarted_machine_state = session
                .machine(restarted_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap();

            assert_eq!(restarted_machine_state.mode(), GbaSerialMode::Normal8);
            assert_ne!(restarted_machine_state.active_transfer_generation(), Some(initial_transfer_generation));

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed machine {restarted_machine_index} locally restart its in-flight Normal8 transfer before the session owner completed it"
                )
            );
            for machine_index in 0..machine_count {
                if machine_index == restarted_machine_index {
                    assert_eq!(
                        active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
                        active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8)
                    );
                    continue;
                }

                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
                    coordinated_transfer_remaining_cycle_count
                );
            }
        },
    );
}

fn run_guest_started_normal_8_later_completion_mode_switch_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    switched_machine_index: usize,
) {
    run_guest_started_normal_8_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            let expected_error_message = build_guest_started_normal_mode_switch_error_message(session, switched_machine_index, GbaSerialMode::Normal8, 0xC000);

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(completion_error.message(), expected_error_message);
            for machine_index in 0..machine_count {
                let serial_port_state = session
                    .machine(machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap();

                if machine_index == switched_machine_index {
                    assert_eq!(serial_port_state.mode(), GbaSerialMode::JoyBus);
                    continue;
                }

                assert_eq!(serial_port_state.mode(), GbaSerialMode::Normal8);
                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
                    coordinated_transfer_remaining_cycle_count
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

fn run_guest_started_normal_32_later_completion_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u32],
) {
    let expected_received_values = build_expected_normal_32_received_values(send_data_values);

    run_guest_started_normal_32_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            let completion_step_outcome = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap();

            assert_eq!(completion_step_outcome.machine_step_outcomes().len(), machine_count);
            assert!(
                !completion_step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
            );
            assert!(
                completion_step_outcome
                    .normal_link_step_outcome()
                    .completed_transfer()
            );
            assert_eq!(
                completion_step_outcome
                    .normal_link_step_outcome()
                    .completed_transfer_mode(),
                Some(GbaSerialMode::Normal32)
            );
            assert_eq!(
                completion_step_outcome
                    .normal_link_step_outcome()
                    .completed_transfer_post_event_cycle_count(),
                Some(3)
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    completion_step_outcome
                        .machine_step_outcome(machine_index)
                        .unwrap()
                        .serial_step_outcome()
                        .transfer_ready_post_event_cycle_count(),
                    Some(3)
                );
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .serial_port_state()
                        .unwrap()
                        .normal_32_data(),
                    expected_received_values[machine_index]
                );
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap(),
                    None
                );
            }
        },
    );
}

fn run_guest_started_normal_32_later_completion_full_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u32],
) {
    let expected_received_values = build_expected_normal_32_received_values(send_data_values);

    run_guest_started_normal_32_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            for machine_index in 0..machine_count {
                session
                    .finish_serial_transfer(
                        machine_index,
                        emulation_gba_serial::GbaSerialTransferCompletion::Normal32 {
                            received_value: expected_received_values[machine_index],
                        },
                        None,
                    )
                    .unwrap();
            }

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                "gba linked session observed an in-flight Normal32 transfer disappear before the session owner completed it"
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap(),
                    None
                );
            }
        },
    );
}

fn run_guest_started_normal_32_later_completion_partial_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u32],
    disappearing_machine_index: usize,
) {
    let expected_received_values = build_expected_normal_32_received_values(send_data_values);

    run_guest_started_normal_32_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            session
                .finish_serial_transfer(
                    disappearing_machine_index,
                    emulation_gba_serial::GbaSerialTransferCompletion::Normal32 {
                        received_value: expected_received_values[disappearing_machine_index],
                    },
                    None,
                )
                .unwrap();

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed only {} of {} attached machines still reporting an in-flight Normal32 transfer before the session owner completed it",
                    machine_count - 1,
                    machine_count
                )
            );
            for machine_index in 0..machine_count {
                let active_transfer = session
                    .machine(machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap();

                if machine_index == disappearing_machine_index {
                    assert_eq!(active_transfer, None);
                    continue;
                }

                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
                    coordinated_transfer_remaining_cycle_count
                );
                assert!(active_transfer.is_some());
            }
        },
    );
}

fn run_guest_started_normal_32_later_completion_request_mutation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u32],
    mutated_machine_index: usize,
    mutated_send_data: u32,
) {
    run_guest_started_normal_32_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            let expected_request = session
                .machine(mutated_machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .unwrap();

            session
                .write_serial_normal_32_data(mutated_machine_index, mutated_send_data)
                .unwrap();

            let current_request = session
                .machine(mutated_machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .unwrap();

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed machine {mutated_machine_index} mutate its in-flight Normal32 transfer from {:?} to {:?} before the session owner completed it",
                    expected_request, current_request
                )
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
                    coordinated_transfer_remaining_cycle_count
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
            assert_eq!(
                session
                    .machine(mutated_machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .normal_32_data(),
                mutated_send_data
            );
        },
    );
}

fn run_guest_started_normal_32_later_completion_cycle_count_mutation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u32],
    mutated_machine_index: usize,
) {
    run_guest_started_normal_32_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            let initial_machine_state = session
                .machine(mutated_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap();
            let expected_configured_transfer_cycle_count = initial_machine_state.configured_transfer_cycle_count().unwrap();
            let expected_transfer_generation = initial_machine_state.active_transfer_generation().unwrap();
            let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(mutated_machine_index).unwrap(), GbaSerialMode::Normal32);
            let reconfigured_control_value = if mutated_machine_index == 0 { 0x5080 } else { 0x5082 };

            session
                .write_serial_control(mutated_machine_index, reconfigured_control_value)
                .unwrap();

            let reconfigured_machine_state = session
                .machine(mutated_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap();
            let mutated_transfer_cycle_count = reconfigured_machine_state
                .configured_transfer_cycle_count()
                .unwrap();

            assert_eq!(reconfigured_machine_state.active_transfer_generation(), Some(expected_transfer_generation));
            assert_eq!(
                active_normal_cycle_count(session.machine(mutated_machine_index).unwrap(), GbaSerialMode::Normal32),
                expected_active_transfer_cycle_count
            );
            assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed machine {mutated_machine_index} mutate its in-flight Normal32 transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
                )
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
                    coordinated_transfer_remaining_cycle_count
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
            assert_eq!(
                active_normal_cycle_count(session.machine(mutated_machine_index).unwrap(), GbaSerialMode::Normal32),
                expected_active_transfer_cycle_count
            );
            assert_eq!(
                session
                    .machine(mutated_machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .configured_transfer_cycle_count(),
                Some(mutated_transfer_cycle_count)
            );
        },
    );
}

fn run_guest_started_normal_32_later_completion_local_restart_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u32],
    restarted_machine_index: usize,
) {
    run_guest_started_normal_32_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            let initial_transfer_generation = session
                .machine(restarted_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .active_transfer_generation()
                .unwrap();

            session
                .write_serial_control(restarted_machine_index, 0x5000)
                .unwrap();
            session
                .write_serial_control(restarted_machine_index, 0x5082)
                .unwrap();

            let restarted_machine_state = session
                .machine(restarted_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap();

            assert_eq!(restarted_machine_state.mode(), GbaSerialMode::Normal32);
            assert_ne!(restarted_machine_state.active_transfer_generation(), Some(initial_transfer_generation));

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed machine {restarted_machine_index} locally restart its in-flight Normal32 transfer before the session owner completed it"
                )
            );
            for machine_index in 0..machine_count {
                if machine_index == restarted_machine_index {
                    assert_eq!(
                        active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
                        active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32)
                    );
                    continue;
                }

                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
                    coordinated_transfer_remaining_cycle_count
                );
            }
        },
    );
}

fn run_guest_started_normal_32_later_completion_mode_switch_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u32],
    switched_machine_index: usize,
) {
    run_guest_started_normal_32_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            let expected_error_message = build_guest_started_normal_mode_switch_error_message(session, switched_machine_index, GbaSerialMode::Normal32, 0xC000);

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(completion_error.message(), expected_error_message);
            for machine_index in 0..machine_count {
                let serial_port_state = session
                    .machine(machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap();

                if machine_index == switched_machine_index {
                    assert_eq!(serial_port_state.mode(), GbaSerialMode::JoyBus);
                    continue;
                }

                assert_eq!(serial_port_state.mode(), GbaSerialMode::Normal32);
                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
                    coordinated_transfer_remaining_cycle_count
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

fn run_guest_started_normal_8_later_completion_session_test<TestBody>(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    test_body: TestBody,
) where
    TestBody: FnOnce(&mut GbaLinkedSession, u32, usize) + Send + 'static,
{
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x4082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut program_load_requests = Vec::with_capacity(send_data_values.len());
            program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios));
            for _secondary_machine_index in 1..send_data_values.len() {
                program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios));
            }
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_normal_8_port(&mut session, machine_index, *send_data_value, 0x4000);
            }

            for _step_index in 0..128 {
                let propagation_step_outcome = session.step(1).unwrap();
                if !propagation_step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
                {
                    continue;
                }

                let coordinated_transfer_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);

                assert!(
                    !propagation_step_outcome
                        .normal_link_step_outcome()
                        .completed_transfer()
                );
                for machine_index in 0..send_data_values.len() {
                    assert_eq!(
                        active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
                        coordinated_transfer_remaining_cycle_count
                    );
                }

                test_body(&mut session, coordinated_transfer_remaining_cycle_count, send_data_values.len());
                return;
            }

            panic!("expected guest execution to expose a fresh Normal8 transfer that the linked session could propagate for later completion");
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_guest_started_normal_32_later_completion_session_test<TestBody>(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u32],
    test_body: TestBody,
) where
    TestBody: FnOnce(&mut GbaLinkedSession, u32, usize) + Send + 'static,
{
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x5082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut program_load_requests = Vec::with_capacity(send_data_values.len());
            program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios));
            for _secondary_machine_index in 1..send_data_values.len() {
                program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios));
            }
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_normal_32_port(&mut session, machine_index, *send_data_value, 0x5000);
            }

            for _step_index in 0..128 {
                let propagation_step_outcome = session.step(1).unwrap();
                if !propagation_step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
                {
                    continue;
                }

                let coordinated_transfer_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);

                assert!(
                    !propagation_step_outcome
                        .normal_link_step_outcome()
                        .completed_transfer()
                );
                for machine_index in 0..send_data_values.len() {
                    assert_eq!(
                        active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
                        coordinated_transfer_remaining_cycle_count
                    );
                }

                test_body(&mut session, coordinated_transfer_remaining_cycle_count, send_data_values.len());
                return;
            }

            panic!("expected guest execution to expose a fresh Normal32 transfer that the linked session could propagate for later completion");
        })
        .unwrap()
        .join()
        .unwrap();
}

fn build_expected_normal_8_received_values(send_data_values: &[u8]) -> Vec<u8> {
    let mut expected_received_values = Vec::with_capacity(send_data_values.len());
    expected_received_values.push(0xFF);
    expected_received_values.extend(
        send_data_values
            .iter()
            .copied()
            .take(send_data_values.len().saturating_sub(1)),
    );
    expected_received_values
}

fn build_expected_normal_32_received_values(send_data_values: &[u32]) -> Vec<u32> {
    let mut expected_received_values = Vec::with_capacity(send_data_values.len());
    expected_received_values.push(0xFFFF_FFFF);
    expected_received_values.extend(
        send_data_values
            .iter()
            .copied()
            .take(send_data_values.len().saturating_sub(1)),
    );
    expected_received_values
}

fn build_guest_started_normal_mode_switch_error_message(
    session: &mut GbaLinkedSession,
    machine_index: usize,
    transfer_mode: GbaSerialMode,
    mode_control_value: u16,
) -> String {
    let initial_mode = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .mode();

    session
        .write_serial_mode_control(machine_index, mode_control_value)
        .unwrap();

    let switched_mode = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .mode();

    assert_eq!(initial_mode, transfer_mode);
    assert_ne!(switched_mode, initial_mode);

    format!(
        "gba linked session observed machine {machine_index} switch serial mode from {:?} to {:?} while a linked {:?} transfer was in progress",
        initial_mode, switched_mode, transfer_mode
    )
}
