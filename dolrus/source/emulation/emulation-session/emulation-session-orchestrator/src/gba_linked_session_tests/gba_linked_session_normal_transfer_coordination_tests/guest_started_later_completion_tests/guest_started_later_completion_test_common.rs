use super::super::super::gba_linked_session_test_support::*;
use std::fmt::Debug;

#[derive(Clone, Copy)]
pub(super) struct GuestStartedNormalTransferSessionTestConfig<Data> {
    pub(super) configured_serial_control_value: u16,
    pub(super) guest_start_control_value: u16,
    pub(super) transfer_mode: GbaSerialMode,
    pub(super) idle_received_value: Data,
    pub(super) configure_port: fn(&mut GbaLinkedSession, usize, Data, u16),
    pub(super) read_received_value: fn(&GbaMachine) -> Data,
    pub(super) write_send_data: fn(&mut GbaLinkedSession, usize, Data),
    pub(super) complete_transfer: fn(Data) -> emulation_gba_serial::GbaSerialTransferCompletion,
    pub(super) cycle_count_mutation_control_value: fn(usize) -> u16,
}

pub(super) fn normal_8_guest_started_transfer_session_test_config() -> GuestStartedNormalTransferSessionTestConfig<u8> {
    GuestStartedNormalTransferSessionTestConfig {
        configured_serial_control_value: 0x4000,
        guest_start_control_value: 0x4082,
        transfer_mode: GbaSerialMode::Normal8,
        idle_received_value: 0xFF,
        configure_port: configure_normal_8_port,
        read_received_value: read_normal_8_data,
        write_send_data: write_normal_8_data,
        complete_transfer: complete_normal_8_transfer,
        cycle_count_mutation_control_value: normal_8_cycle_count_mutation_control_value,
    }
}

pub(super) fn normal_32_guest_started_transfer_session_test_config() -> GuestStartedNormalTransferSessionTestConfig<u32> {
    GuestStartedNormalTransferSessionTestConfig {
        configured_serial_control_value: 0x5000,
        guest_start_control_value: 0x5082,
        transfer_mode: GbaSerialMode::Normal32,
        idle_received_value: 0xFFFF_FFFF,
        configure_port: configure_normal_32_port,
        read_received_value: read_normal_32_data,
        write_send_data: write_normal_32_data,
        complete_transfer: complete_normal_32_transfer,
        cycle_count_mutation_control_value: normal_32_cycle_count_mutation_control_value,
    }
}

pub(super) fn run_guest_started_normal_later_completion_session_test<Data, TestBody>(
    config: GuestStartedNormalTransferSessionTestConfig<Data>,
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[Data],
    test_body: TestBody,
) where
    Data: Copy + Send + 'static,
    TestBody: FnOnce(&mut GbaLinkedSession, u32, usize) + Send + 'static,
{
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(config.guest_start_control_value);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut program_load_requests = Vec::with_capacity(send_data_values.len());
            program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios));
            for _secondary_machine_index in 1..send_data_values.len() {
                program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios));
            }
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().copied().enumerate() {
                (config.configure_port)(&mut session, machine_index, send_data_value, config.configured_serial_control_value);
            }

            for _step_index in 0..128 {
                let propagation_step_outcome = session.step(1).unwrap();
                if !propagation_step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
                {
                    continue;
                }

                let coordinated_transfer_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), config.transfer_mode);

                assert!(
                    !propagation_step_outcome
                        .normal_link_step_outcome()
                        .completed_transfer()
                );
                for machine_index in 0..send_data_values.len() {
                    assert_eq!(
                        active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), config.transfer_mode),
                        coordinated_transfer_remaining_cycle_count
                    );
                }

                test_body(&mut session, coordinated_transfer_remaining_cycle_count, send_data_values.len());
                return;
            }

            panic!(
                "expected guest execution to expose a fresh {:?} transfer that the linked session could propagate for later completion",
                config.transfer_mode
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

pub(super) fn run_guest_started_normal_serial_irq_timing_test<Data>(
    config: GuestStartedNormalTransferSessionTestConfig<Data>,
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[Data],
) where
    Data: Copy + Send + 'static,
{
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_guest_started_serial_irq_timing_test_bios(config.guest_start_control_value);
            let waiting_bios = build_serial_irq_timing_test_bios();
            let mut program_load_requests = Vec::with_capacity(send_data_values.len());
            program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios));
            for _secondary_machine_index in 1..send_data_values.len() {
                program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&waiting_bios));
            }
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().copied().enumerate() {
                (config.configure_port)(&mut session, machine_index, send_data_value, config.configured_serial_control_value);
            }

            for _step_index in 0..128 {
                let propagation_step_outcome = session.step(1).unwrap();
                if !propagation_step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
                {
                    continue;
                }

                let coordinated_transfer_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), config.transfer_mode);

                assert_eq!(propagation_step_outcome.machine_step_outcomes().len(), send_data_values.len());
                assert!(
                    !propagation_step_outcome
                        .normal_link_step_outcome()
                        .completed_transfer()
                );
                for machine_index in 0..send_data_values.len() {
                    assert_eq!(
                        active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), config.transfer_mode),
                        coordinated_transfer_remaining_cycle_count
                    );
                    assert_eq!(
                        session
                            .machine(machine_index)
                            .unwrap()
                            .arm7tdmi_register_file()
                            .read_register(7)
                            .unwrap(),
                        0
                    );
                }

                let completion_step_outcome = session
                    .step(coordinated_transfer_remaining_cycle_count + 3)
                    .unwrap();

                assert_eq!(completion_step_outcome.machine_step_outcomes().len(), send_data_values.len());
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
                    Some(config.transfer_mode)
                );
                assert_eq!(
                    completion_step_outcome
                        .normal_link_step_outcome()
                        .completed_transfer_post_event_cycle_count(),
                    Some(3)
                );
                for machine_index in 0..send_data_values.len() {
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
                            .arm7tdmi_register_file()
                            .read_register(7)
                            .unwrap(),
                        0
                    );
                }

                session.step(5).unwrap();

                for machine_index in 0..send_data_values.len() {
                    assert_eq!(
                        session
                            .machine(machine_index)
                            .unwrap()
                            .arm7tdmi_register_file()
                            .read_register(7)
                            .unwrap(),
                        0x77
                    );
                }

                return;
            }

            panic!(
                "expected guest execution to expose a fresh {:?} transfer that the linked session could propagate for later completion",
                config.transfer_mode
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

pub(super) fn run_guest_started_normal_later_completion_success_test<Data>(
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
                Some(config.transfer_mode)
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
                    (config.read_received_value)(session.machine(machine_index).unwrap()),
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

pub(super) fn run_guest_started_normal_later_completion_full_disappearance_test<Data>(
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

pub(super) fn run_guest_started_normal_later_completion_partial_disappearance_test<Data>(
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

pub(super) fn run_guest_started_normal_later_completion_request_mutation_test<Data>(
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

pub(super) fn run_guest_started_normal_later_completion_remaining_cycle_divergence_test<Data>(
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

pub(super) fn run_guest_started_normal_later_completion_cycle_count_mutation_test<Data>(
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

pub(super) fn run_guest_started_normal_later_completion_local_restart_test<Data>(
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

pub(super) fn run_guest_started_normal_later_completion_mode_switch_test<Data>(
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

pub(super) fn build_expected_normal_received_values<Data: Copy>(
    send_data_values: &[Data],
    idle_received_value: Data,
) -> Vec<Data> {
    let mut expected_received_values = Vec::with_capacity(send_data_values.len());
    expected_received_values.push(idle_received_value);
    expected_received_values.extend(
        send_data_values
            .iter()
            .copied()
            .take(send_data_values.len().saturating_sub(1)),
    );
    expected_received_values
}

pub(super) fn build_guest_started_normal_mode_switch_error_message(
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

fn read_normal_8_data(machine: &GbaMachine) -> u8 {
    machine.serial_port_state().unwrap().normal_8_data()
}

fn write_normal_8_data(
    session: &mut GbaLinkedSession,
    machine_index: usize,
    send_data: u8,
) {
    session
        .write_serial_normal_8_data(machine_index, send_data)
        .unwrap();
}

fn complete_normal_8_transfer(received_value: u8) -> emulation_gba_serial::GbaSerialTransferCompletion {
    emulation_gba_serial::GbaSerialTransferCompletion::Normal8 { received_value }
}

fn normal_8_cycle_count_mutation_control_value(machine_index: usize) -> u16 {
    if machine_index == 0 { 0x4080 } else { 0x4082 }
}

fn read_normal_32_data(machine: &GbaMachine) -> u32 {
    machine.serial_port_state().unwrap().normal_32_data()
}

fn write_normal_32_data(
    session: &mut GbaLinkedSession,
    machine_index: usize,
    send_data: u32,
) {
    session
        .write_serial_normal_32_data(machine_index, send_data)
        .unwrap();
}

fn complete_normal_32_transfer(received_value: u32) -> emulation_gba_serial::GbaSerialTransferCompletion {
    emulation_gba_serial::GbaSerialTransferCompletion::Normal32 { received_value }
}

fn normal_32_cycle_count_mutation_control_value(machine_index: usize) -> u16 {
    if machine_index == 0 { 0x5080 } else { 0x5082 }
}
