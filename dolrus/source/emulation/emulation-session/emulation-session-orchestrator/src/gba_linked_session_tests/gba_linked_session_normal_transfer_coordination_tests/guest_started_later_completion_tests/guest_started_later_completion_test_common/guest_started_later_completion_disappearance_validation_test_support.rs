use super::super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_session_test_support::{
    GuestStartedNormalTransferSessionTestConfig, build_expected_normal_received_values, run_guest_started_normal_later_completion_session_test,
};
use std::fmt::Debug;

pub(crate) fn run_guest_started_normal_later_completion_full_disappearance_test<Data>(
    config: GuestStartedNormalTransferSessionTestConfig<Data>,
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[Data],
) where
    Data: Copy + Debug + PartialEq + Send + 'static,
{
    let expected_received_values = build_expected_normal_received_values(send_data_values, config.idle_received_value);

    run_guest_started_normal_later_completion_session_test(
        config,
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            for machine_index in 0..machine_count {
                assert!(
                    session
                        .advance_serial_transfer_cycles(machine_index, coordinated_transfer_remaining_cycle_count)
                        .unwrap()
                );
                session
                    .finish_serial_transfer(machine_index, (config.complete_transfer)(expected_received_values[machine_index]), None)
                    .unwrap();
            }

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed an in-flight {:?} transfer disappear before the session owner completed it",
                    config.transfer_mode
                )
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

pub(crate) fn run_guest_started_normal_later_completion_partial_disappearance_test<Data>(
    config: GuestStartedNormalTransferSessionTestConfig<Data>,
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[Data],
    disappearing_machine_index: usize,
) where
    Data: Copy + Debug + PartialEq + Send + 'static,
{
    let expected_received_values = build_expected_normal_received_values(send_data_values, config.idle_received_value);

    run_guest_started_normal_later_completion_session_test(
        config,
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            assert!(
                session
                    .advance_serial_transfer_cycles(disappearing_machine_index, coordinated_transfer_remaining_cycle_count)
                    .unwrap()
            );
            session
                .finish_serial_transfer(
                    disappearing_machine_index,
                    (config.complete_transfer)(expected_received_values[disappearing_machine_index]),
                    None,
                )
                .unwrap();

            let completion_error = session
                .step(coordinated_transfer_remaining_cycle_count + 3)
                .unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed only {} of {} attached machines still reporting an in-flight {:?} transfer before the session owner completed it",
                    machine_count - 1,
                    machine_count,
                    config.transfer_mode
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
                    active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), config.transfer_mode),
                    coordinated_transfer_remaining_cycle_count
                );
                assert!(active_transfer.is_some());
            }
        },
    );
}
