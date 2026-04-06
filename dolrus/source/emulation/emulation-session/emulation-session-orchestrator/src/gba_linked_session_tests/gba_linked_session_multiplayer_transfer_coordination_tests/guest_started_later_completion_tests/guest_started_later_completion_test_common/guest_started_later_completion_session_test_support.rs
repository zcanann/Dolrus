use super::super::super::super::gba_linked_session_test_support::*;

pub(crate) fn run_guest_started_multiplayer_later_completion_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    expected_receive_data: &[u16; 4],
) {
    let expected_receive_data = *expected_receive_data;

    run_guest_started_multiplayer_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_cycle_count, machine_count| {
            let completion_step_outcome = session.step(coordinated_transfer_cycle_count + 3).unwrap();

            assert_eq!(completion_step_outcome.machine_step_outcomes().len(), machine_count);
            assert!(
                !completion_step_outcome
                    .multiplayer_link_step_outcome()
                    .propagated_master_transfer_start()
            );
            assert!(
                completion_step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer()
            );
            assert_eq!(
                completion_step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer_post_event_cycle_count(),
                Some(3)
            );
            for machine_index in 0..machine_count {
                assert!(
                    !completion_step_outcome
                        .machine_step_outcome(machine_index)
                        .unwrap()
                        .serial_step_outcome()
                        .advanced_transfer()
                );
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
                        .multiplayer_receive_data(),
                    expected_receive_data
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

pub(crate) fn run_guest_started_multiplayer_propagation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut program_load_requests = Vec::with_capacity(send_data_values.len());
            program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios));
            for _secondary_machine_index in 1..send_data_values.len() {
                program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios));
            }
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_multiplayer_port(&mut session, machine_index, *send_data_value, 0x2000);
            }

            for _step_index in 0..128 {
                let step_outcome = session.step(1).unwrap();
                if !step_outcome
                    .multiplayer_link_step_outcome()
                    .propagated_master_transfer_start()
                {
                    continue;
                }

                let coordinated_transfer_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

                assert_eq!(step_outcome.machine_step_outcomes().len(), send_data_values.len());
                assert!(
                    !step_outcome
                        .multiplayer_link_step_outcome()
                        .completed_transfer()
                );
                for machine_index in 0..send_data_values.len() {
                    assert_eq!(
                        active_multiplayer_cycle_count(session.machine(machine_index).unwrap()),
                        coordinated_transfer_cycle_count
                    );
                    assert_eq!(
                        active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
                        coordinated_transfer_cycle_count
                    );
                }
                return;
            }

            panic!("expected guest execution to expose a fresh multiplayer master transfer that the linked session could propagate");
        })
        .unwrap()
        .join()
        .unwrap();
}

pub(crate) fn run_guest_started_multiplayer_same_step_budget_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut program_load_requests = Vec::with_capacity(send_data_values.len());
            program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios));
            for _secondary_machine_index in 1..send_data_values.len() {
                program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios));
            }
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_multiplayer_port(&mut session, machine_index, *send_data_value, 0x2000);
            }

            let step_outcome = session.step(20_000).unwrap();
            let coordinated_transfer_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert_eq!(step_outcome.machine_step_outcomes().len(), send_data_values.len());
            assert!(
                step_outcome
                    .multiplayer_link_step_outcome()
                    .propagated_master_transfer_start()
            );
            assert!(
                !step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer()
            );
            for machine_index in 0..send_data_values.len() {
                assert_eq!(
                    active_multiplayer_cycle_count(session.machine(machine_index).unwrap()),
                    coordinated_transfer_cycle_count
                );
                assert_eq!(
                    active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
                    coordinated_transfer_cycle_count
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

pub(crate) fn run_guest_started_multiplayer_serial_irq_timing_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_guest_started_serial_irq_timing_test_bios(0x6082);
            let waiting_bios = build_serial_irq_timing_test_bios();
            let mut program_load_requests = Vec::with_capacity(send_data_values.len());
            program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios));
            for _secondary_machine_index in 1..send_data_values.len() {
                program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&waiting_bios));
            }
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_multiplayer_port(&mut session, machine_index, *send_data_value, 0x6000);
            }

            let propagation_step_outcome = session.step(20_000).unwrap();
            let coordinated_transfer_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert_eq!(propagation_step_outcome.machine_step_outcomes().len(), send_data_values.len());
            assert!(
                propagation_step_outcome
                    .multiplayer_link_step_outcome()
                    .propagated_master_transfer_start()
            );
            assert!(
                !propagation_step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer()
            );
            for machine_index in 0..send_data_values.len() {
                assert_eq!(
                    active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
                    coordinated_transfer_cycle_count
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

            let completion_step_outcome = session.step(coordinated_transfer_cycle_count + 3).unwrap();

            assert_eq!(completion_step_outcome.machine_step_outcomes().len(), send_data_values.len());
            assert!(
                !completion_step_outcome
                    .multiplayer_link_step_outcome()
                    .propagated_master_transfer_start()
            );
            assert!(
                completion_step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer()
            );
            assert_eq!(
                completion_step_outcome
                    .multiplayer_link_step_outcome()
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
        })
        .unwrap()
        .join()
        .unwrap();
}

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

pub(crate) fn run_guest_started_multiplayer_later_completion_session_test<TestBody>(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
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
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut program_load_requests = Vec::with_capacity(send_data_values.len());
            program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios));
            for _secondary_machine_index in 1..send_data_values.len() {
                program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios));
            }
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_multiplayer_port(&mut session, machine_index, *send_data_value, 0x2000);
            }

            let propagation_step_outcome = session.step(20_000).unwrap();
            let coordinated_transfer_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert!(
                propagation_step_outcome
                    .multiplayer_link_step_outcome()
                    .propagated_master_transfer_start()
            );
            assert!(
                !propagation_step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer()
            );
            for machine_index in 0..send_data_values.len() {
                assert_eq!(
                    active_multiplayer_remaining_cycle_count(session.machine(machine_index).unwrap()),
                    coordinated_transfer_cycle_count
                );
            }

            test_body(&mut session, coordinated_transfer_cycle_count, send_data_values.len());
        })
        .unwrap()
        .join()
        .unwrap();
}
