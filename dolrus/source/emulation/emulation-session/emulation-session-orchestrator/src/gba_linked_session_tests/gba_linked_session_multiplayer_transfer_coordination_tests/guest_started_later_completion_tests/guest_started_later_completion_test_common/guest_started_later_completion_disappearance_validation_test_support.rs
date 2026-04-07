use super::super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_session_test_support::run_guest_started_multiplayer_later_completion_session_test;

pub(crate) fn run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    disappearing_machine_index: usize,
    disappearing_machine_receive_data: [u16; 4],
) {
    run_guest_started_multiplayer_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_cycle_count, machine_count| {
            assert!(
                session
                    .advance_serial_transfer_cycles(disappearing_machine_index, coordinated_transfer_cycle_count)
                    .unwrap()
            );
            session
                .finish_serial_transfer(
                    disappearing_machine_index,
                    emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                        received_data: disappearing_machine_receive_data,
                    },
                    None,
                )
                .unwrap();

            let completion_error = session.step(coordinated_transfer_cycle_count + 3).unwrap_err();

            assert_eq!(
                completion_error.message(),
                format!(
                    "gba linked session observed only {} of {} attached machines still reporting an in-flight Multiplayer transfer before the session owner completed it",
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
                    active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
                    coordinated_transfer_cycle_count
                );
                assert!(active_transfer.is_some());
            }
        },
    );
}

pub(crate) fn run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    received_data: [u16; 4],
) {
    run_guest_started_multiplayer_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_cycle_count, machine_count| {
            for machine_index in 0..machine_count {
                assert!(
                    session
                        .advance_serial_transfer_cycles(machine_index, coordinated_transfer_cycle_count)
                        .unwrap()
                );
                session
                    .finish_serial_transfer(
                        machine_index,
                        emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer { received_data },
                        None,
                    )
                    .unwrap();
            }

            let completion_error = session.step(coordinated_transfer_cycle_count + 3).unwrap_err();

            assert_eq!(
                completion_error.message(),
                "gba linked session observed an in-flight Multiplayer transfer disappear before the session owner completed it"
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
