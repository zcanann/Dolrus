use super::super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_session_test_support::run_guest_started_multiplayer_later_completion_session_test;

pub(crate) fn run_guest_started_multiplayer_later_completion_mode_switch_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    switched_machine_index: usize,
) {
    run_guest_started_multiplayer_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_cycle_count, machine_count| {
            let expected_error_message = build_guest_started_multiplayer_mode_switch_error_message(session, switched_machine_index, 0xC000);

            let completion_error = session.step(coordinated_transfer_cycle_count + 3).unwrap_err();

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

                assert_eq!(serial_port_state.mode(), GbaSerialMode::Multiplayer);
                assert_eq!(
                    active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
                    coordinated_transfer_cycle_count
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

pub(crate) fn run_guest_started_multiplayer_later_completion_validation_test<MutateSession, AssertMutation>(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    mutate_session: MutateSession,
    assert_mutation: AssertMutation,
) where
    MutateSession: FnOnce(&mut GbaLinkedSession) -> String + Send + 'static,
    AssertMutation: FnOnce(&GbaLinkedSession) + Send + 'static,
{
    run_guest_started_multiplayer_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_cycle_count, machine_count| {
            let expected_error_message = mutate_session(session);

            let completion_error = session.step(coordinated_transfer_cycle_count + 3).unwrap_err();

            assert_eq!(completion_error.message(), expected_error_message);
            for machine_index in 0..machine_count {
                assert_eq!(
                    active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
                    coordinated_transfer_cycle_count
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
            assert_mutation(session);
        },
    );
}

pub(crate) fn build_guest_started_multiplayer_request_mutation_error_message(
    session: &mut GbaLinkedSession,
    machine_index: usize,
    mutate_session: impl FnOnce(&mut GbaLinkedSession),
) -> String {
    let expected_request = session
        .machine(machine_index)
        .unwrap()
        .active_serial_transfer()
        .unwrap()
        .unwrap();

    mutate_session(session);

    let current_request = session
        .machine(machine_index)
        .unwrap()
        .active_serial_transfer()
        .unwrap()
        .unwrap();

    format!(
        "gba linked session observed machine {machine_index} mutate its in-flight Multiplayer transfer from {:?} to {:?} before the session owner completed it",
        expected_request, current_request
    )
}

pub(crate) fn build_guest_started_multiplayer_transfer_cycle_count_mutation_error_message(
    session: &mut GbaLinkedSession,
    machine_index: usize,
    reconfigured_serial_control: u16,
) -> String {
    let initial_machine_state = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let expected_transfer_cycle_count = initial_machine_state.configured_transfer_cycle_count().unwrap();
    let expected_transfer_generation = initial_machine_state.active_transfer_generation().unwrap();

    session
        .write_serial_control(machine_index, reconfigured_serial_control)
        .unwrap();

    let reconfigured_machine_state = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();
    let mutated_transfer_cycle_count = reconfigured_machine_state
        .configured_transfer_cycle_count()
        .unwrap();

    assert_eq!(reconfigured_machine_state.active_transfer_generation(), Some(expected_transfer_generation));
    assert_ne!(mutated_transfer_cycle_count, expected_transfer_cycle_count);

    format!(
        "gba linked session observed machine {machine_index} mutate its in-flight Multiplayer transfer cycle count from {expected_transfer_cycle_count} to {mutated_transfer_cycle_count} before the session owner completed it"
    )
}

pub(crate) fn build_guest_started_multiplayer_ready_state_mutation_error_message(
    session: &mut GbaLinkedSession,
    machine_index: usize,
    mutated_ready_state: bool,
) -> String {
    let initial_ready_state = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .multiplayer_ready();

    assert_ne!(initial_ready_state, mutated_ready_state);
    session
        .set_serial_multiplayer_ready(machine_index, mutated_ready_state)
        .unwrap();

    format!(
        "gba linked session observed machine {machine_index} mutate its in-flight Multiplayer ready state from {initial_ready_state} to {mutated_ready_state} before the session owner completed it"
    )
}

pub(crate) fn build_guest_started_multiplayer_local_restart_error_message(
    session: &mut GbaLinkedSession,
    machine_index: usize,
) -> String {
    let initial_transfer_generation = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .active_transfer_generation()
        .unwrap();

    session
        .write_serial_mode_control(machine_index, 0xC000)
        .unwrap();
    session
        .write_serial_mode_control(machine_index, 0x0000)
        .unwrap();
    session.write_serial_control(machine_index, 0x2082).unwrap();

    let restarted_machine_state = session
        .machine(machine_index)
        .unwrap()
        .serial_port_state()
        .unwrap();

    assert_eq!(restarted_machine_state.mode(), GbaSerialMode::Multiplayer);
    assert_ne!(restarted_machine_state.active_transfer_generation(), Some(initial_transfer_generation));

    format!("gba linked session observed machine {machine_index} locally restart its in-flight Multiplayer transfer before the session owner completed it")
}

pub(crate) fn build_guest_started_multiplayer_mode_switch_error_message(
    session: &mut GbaLinkedSession,
    machine_index: usize,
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

    assert_eq!(initial_mode, GbaSerialMode::Multiplayer);
    assert_ne!(switched_mode, initial_mode);

    format!(
        "gba linked session observed machine {machine_index} switch serial mode from {:?} to {:?} while a linked Multiplayer transfer was in progress",
        initial_mode, switched_mode
    )
}
