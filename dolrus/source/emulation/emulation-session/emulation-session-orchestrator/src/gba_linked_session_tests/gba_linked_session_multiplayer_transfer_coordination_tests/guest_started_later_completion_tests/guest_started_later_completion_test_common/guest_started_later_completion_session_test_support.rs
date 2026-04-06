use super::super::super::super::gba_linked_session_test_support::*;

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
