use super::super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_session_test_support::{
    GuestStartedNormalTransferSessionTestConfig, build_expected_normal_received_values, run_guest_started_normal_later_completion_session_test,
};
use std::fmt::Debug;

pub(crate) fn run_guest_started_normal_serial_irq_timing_test<Data>(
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

pub(crate) fn run_guest_started_normal_later_completion_success_test<Data>(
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
