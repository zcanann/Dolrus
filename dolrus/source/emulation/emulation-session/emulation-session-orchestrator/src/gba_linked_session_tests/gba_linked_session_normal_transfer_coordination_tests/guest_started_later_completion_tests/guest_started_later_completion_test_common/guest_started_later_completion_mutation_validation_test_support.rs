use super::super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_session_test_support::{
    GuestStartedNormalTransferSessionTestConfig, build_guest_started_normal_mode_switch_error_message, run_guest_started_normal_later_completion_session_test,
};
use std::fmt::Debug;

pub(crate) fn run_guest_started_normal_later_completion_request_mutation_test<Data>(
    config: GuestStartedNormalTransferSessionTestConfig<Data>,
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[Data],
    mutated_machine_index: usize,
    mutated_send_data: Data,
) where
    Data: Copy + Debug + PartialEq + Send + 'static,
{
    run_guest_started_normal_later_completion_session_test(
        config,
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

            (config.write_send_data)(session, mutated_machine_index, mutated_send_data);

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
                    "gba linked session observed machine {mutated_machine_index} mutate its in-flight {:?} transfer from {:?} to {:?} before the session owner completed it",
                    config.transfer_mode, expected_request, current_request
                )
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), config.transfer_mode),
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
            assert_eq!((config.read_received_value)(session.machine(mutated_machine_index).unwrap()), mutated_send_data);
        },
    );
}

pub(crate) fn run_guest_started_normal_later_completion_remaining_cycle_divergence_test<Data>(
    config: GuestStartedNormalTransferSessionTestConfig<Data>,
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[Data],
    diverged_machine_index: usize,
) where
    Data: Copy + Debug + PartialEq + Send + 'static,
{
    run_guest_started_normal_later_completion_session_test(
        config,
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
                    "gba linked session observed machine {diverged_machine_index} mutate its in-flight {:?} transfer from {:?} to {:?} before the session owner completed it",
                    config.transfer_mode, expected_request, current_request
                )
            );
            for machine_index in 0..machine_count {
                let expected_remaining_cycle_count = if machine_index == diverged_machine_index {
                    coordinated_transfer_remaining_cycle_count - 1
                } else {
                    coordinated_transfer_remaining_cycle_count
                };

                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), config.transfer_mode),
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

pub(crate) fn run_guest_started_normal_later_completion_cycle_count_mutation_test<Data>(
    config: GuestStartedNormalTransferSessionTestConfig<Data>,
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[Data],
    mutated_machine_index: usize,
) where
    Data: Copy + Debug + PartialEq + Send + 'static,
{
    run_guest_started_normal_later_completion_session_test(
        config,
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
            let expected_active_transfer_cycle_count = active_normal_cycle_count(session.machine(mutated_machine_index).unwrap(), config.transfer_mode);
            let reconfigured_control_value = (config.cycle_count_mutation_control_value)(mutated_machine_index);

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
                active_normal_cycle_count(session.machine(mutated_machine_index).unwrap(), config.transfer_mode),
                expected_active_transfer_cycle_count
            );
            assert_ne!(mutated_transfer_cycle_count, expected_configured_transfer_cycle_count);

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed machine {mutated_machine_index} mutate its in-flight {:?} transfer cycle count from {expected_configured_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it",
                    config.transfer_mode
                )
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), config.transfer_mode),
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
                active_normal_cycle_count(session.machine(mutated_machine_index).unwrap(), config.transfer_mode),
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

pub(crate) fn run_guest_started_normal_later_completion_local_restart_test<Data>(
    config: GuestStartedNormalTransferSessionTestConfig<Data>,
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[Data],
    restarted_machine_index: usize,
) where
    Data: Copy + Debug + PartialEq + Send + 'static,
{
    run_guest_started_normal_later_completion_session_test(
        config,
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
                .write_serial_control(restarted_machine_index, config.configured_serial_control_value)
                .unwrap();
            session
                .write_serial_control(restarted_machine_index, config.guest_start_control_value)
                .unwrap();

            let restarted_machine_state = session
                .machine(restarted_machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap();

            assert_eq!(restarted_machine_state.mode(), config.transfer_mode);
            assert_ne!(restarted_machine_state.active_transfer_generation(), Some(initial_transfer_generation));

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed machine {restarted_machine_index} locally restart its in-flight {:?} transfer before the session owner completed it",
                    config.transfer_mode
                )
            );
            for machine_index in 0..machine_count {
                if machine_index == restarted_machine_index {
                    assert_eq!(
                        active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), config.transfer_mode),
                        active_normal_cycle_count(session.machine(machine_index).unwrap(), config.transfer_mode)
                    );
                    continue;
                }

                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), config.transfer_mode),
                    coordinated_transfer_remaining_cycle_count
                );
            }
        },
    );
}

pub(crate) fn run_guest_started_normal_later_completion_mode_switch_test<Data>(
    config: GuestStartedNormalTransferSessionTestConfig<Data>,
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[Data],
    switched_machine_index: usize,
) where
    Data: Copy + Debug + PartialEq + Send + 'static,
{
    run_guest_started_normal_later_completion_session_test(
        config,
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            let expected_error_message = build_guest_started_normal_mode_switch_error_message(session, switched_machine_index, config.transfer_mode, 0xC000);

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

                assert_eq!(serial_port_state.mode(), config.transfer_mode);
                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), config.transfer_mode),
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
