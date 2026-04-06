use super::super::super::super::gba_linked_session_test_support::*;

#[derive(Clone, Copy)]
pub(crate) struct GuestStartedNormalTransferSessionTestConfig<Data> {
    pub(crate) configured_serial_control_value: u16,
    pub(crate) guest_start_control_value: u16,
    pub(crate) transfer_mode: GbaSerialMode,
    pub(crate) idle_received_value: Data,
    pub(crate) configure_port: fn(&mut GbaLinkedSession, usize, Data, u16),
    pub(crate) read_received_value: fn(&GbaMachine) -> Data,
    pub(crate) write_send_data: fn(&mut GbaLinkedSession, usize, Data),
    pub(crate) complete_transfer: fn(Data) -> emulation_gba_serial::GbaSerialTransferCompletion,
    pub(crate) cycle_count_mutation_control_value: fn(usize) -> u16,
}

pub(crate) fn run_guest_started_normal_later_completion_session_test<Data, TestBody>(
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
