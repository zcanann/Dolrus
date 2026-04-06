use super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_test_common::*;

pub(crate) fn run_guest_started_normal_8_later_completion_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
) {
    let expected_received_values = build_expected_normal_received_values(send_data_values, 0xFF);

    run_guest_started_normal_later_completion_session_test(
        normal_8_guest_started_transfer_session_test_config(),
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

pub(crate) fn run_guest_started_normal_8_serial_irq_timing_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
) {
    run_guest_started_normal_serial_irq_timing_test(normal_8_guest_started_transfer_session_test_config(), thread_name, session_id, send_data_values);
}

pub(crate) fn run_guest_started_normal_8_later_completion_full_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
) {
    let expected_received_values = build_expected_normal_received_values(send_data_values, 0xFF);

    run_guest_started_normal_later_completion_session_test(
        normal_8_guest_started_transfer_session_test_config(),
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

pub(crate) fn run_guest_started_normal_8_later_completion_partial_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    disappearing_machine_index: usize,
) {
    let expected_received_values = build_expected_normal_received_values(send_data_values, 0xFF);

    run_guest_started_normal_later_completion_session_test(
        normal_8_guest_started_transfer_session_test_config(),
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

pub(crate) fn run_guest_started_normal_8_later_completion_request_mutation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    mutated_machine_index: usize,
    mutated_send_data: u8,
) {
    run_guest_started_normal_later_completion_session_test(
        normal_8_guest_started_transfer_session_test_config(),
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

pub(crate) fn run_guest_started_normal_8_later_completion_remaining_cycle_divergence_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    diverged_machine_index: usize,
) {
    run_guest_started_normal_later_completion_session_test(
        normal_8_guest_started_transfer_session_test_config(),
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            let expected_request = session
                .machine(diverged_machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .unwrap();

            assert!(
                !session
                    .advance_serial_transfer_cycles(diverged_machine_index, 1)
                    .unwrap()
            );

            let current_request = session
                .machine(diverged_machine_index)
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
                    "gba linked session observed machine {diverged_machine_index} mutate its in-flight Normal8 transfer from {:?} to {:?} before the session owner completed it",
                    expected_request, current_request
                )
            );
            for machine_index in 0..machine_count {
                let expected_remaining_cycle_count = if machine_index == diverged_machine_index {
                    coordinated_transfer_remaining_cycle_count - 1
                } else {
                    coordinated_transfer_remaining_cycle_count
                };

                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
                    expected_remaining_cycle_count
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

pub(crate) fn run_guest_started_normal_8_later_completion_cycle_count_mutation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    mutated_machine_index: usize,
) {
    run_guest_started_normal_later_completion_session_test(
        normal_8_guest_started_transfer_session_test_config(),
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

pub(crate) fn run_guest_started_normal_8_later_completion_local_restart_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    restarted_machine_index: usize,
) {
    run_guest_started_normal_later_completion_session_test(
        normal_8_guest_started_transfer_session_test_config(),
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

pub(crate) fn run_guest_started_normal_8_later_completion_mode_switch_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    switched_machine_index: usize,
) {
    run_guest_started_normal_later_completion_session_test(
        normal_8_guest_started_transfer_session_test_config(),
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
