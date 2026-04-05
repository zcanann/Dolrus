use super::super::gba_linked_session_test_support::*;

#[test]
fn step_completes_guest_started_normal_8_transfers_on_a_later_session_owned_step() {
    run_guest_started_normal_8_later_completion_test("emulation-session-guest-start-normal-8-later-completion-test", SessionId(265), &[0x11, 0x22]);
}

#[test]
fn step_completes_three_machine_guest_started_normal_8_transfers_on_a_later_session_owned_step() {
    run_guest_started_normal_8_later_completion_test(
        "emulation-session-three-machine-guest-start-normal-8-later-completion-test",
        SessionId(266),
        &[0x11, 0x22, 0x33],
    );
}

#[test]
fn step_completes_four_machine_guest_started_normal_8_transfers_on_a_later_session_owned_step() {
    run_guest_started_normal_8_later_completion_test(
        "emulation-session-four-machine-guest-start-normal-8-later-completion-test",
        SessionId(267),
        &[0x11, 0x22, 0x33, 0x44],
    );
}

#[test]
fn step_rejects_fully_cleared_guest_started_normal_8_transfer_before_later_completion() {
    run_guest_started_normal_8_later_completion_full_disappearance_test(
        "emulation-session-guest-start-normal-8-full-disappearance-test",
        SessionId(268),
        &[0x11, 0x22],
    );
}

#[test]
fn step_rejects_fully_cleared_three_machine_guest_started_normal_8_transfer_before_later_completion() {
    run_guest_started_normal_8_later_completion_full_disappearance_test(
        "emulation-session-three-machine-guest-start-normal-8-full-disappearance-test",
        SessionId(269),
        &[0x11, 0x22, 0x33],
    );
}

#[test]
fn step_rejects_fully_cleared_four_machine_guest_started_normal_8_transfer_before_later_completion() {
    run_guest_started_normal_8_later_completion_full_disappearance_test(
        "emulation-session-four-machine-guest-start-normal-8-full-disappearance-test",
        SessionId(270),
        &[0x11, 0x22, 0x33, 0x44],
    );
}

#[test]
fn step_completes_guest_started_normal_32_transfers_on_a_later_session_owned_step() {
    run_guest_started_normal_32_later_completion_test(
        "emulation-session-guest-start-normal-32-later-completion-test",
        SessionId(271),
        &[0x1122_3344, 0x5566_7788],
    );
}

#[test]
fn step_completes_three_machine_guest_started_normal_32_transfers_on_a_later_session_owned_step() {
    run_guest_started_normal_32_later_completion_test(
        "emulation-session-three-machine-guest-start-normal-32-later-completion-test",
        SessionId(272),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
    );
}

#[test]
fn step_completes_four_machine_guest_started_normal_32_transfers_on_a_later_session_owned_step() {
    run_guest_started_normal_32_later_completion_test(
        "emulation-session-four-machine-guest-start-normal-32-later-completion-test",
        SessionId(273),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
    );
}

#[test]
fn step_rejects_fully_cleared_guest_started_normal_32_transfer_before_later_completion() {
    run_guest_started_normal_32_later_completion_full_disappearance_test(
        "emulation-session-guest-start-normal-32-full-disappearance-test",
        SessionId(274),
        &[0x1122_3344, 0x5566_7788],
    );
}

#[test]
fn step_rejects_fully_cleared_three_machine_guest_started_normal_32_transfer_before_later_completion() {
    run_guest_started_normal_32_later_completion_full_disappearance_test(
        "emulation-session-three-machine-guest-start-normal-32-full-disappearance-test",
        SessionId(275),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
    );
}

#[test]
fn step_rejects_fully_cleared_four_machine_guest_started_normal_32_transfer_before_later_completion() {
    run_guest_started_normal_32_later_completion_full_disappearance_test(
        "emulation-session-four-machine-guest-start-normal-32-full-disappearance-test",
        SessionId(276),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
    );
}

fn run_guest_started_normal_8_later_completion_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
) {
    let expected_received_values = build_expected_normal_8_received_values(send_data_values);

    run_guest_started_normal_8_later_completion_session_test(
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

fn run_guest_started_normal_8_later_completion_full_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
) {
    let expected_received_values = build_expected_normal_8_received_values(send_data_values);

    run_guest_started_normal_8_later_completion_session_test(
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

fn run_guest_started_normal_32_later_completion_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u32],
) {
    let expected_received_values = build_expected_normal_32_received_values(send_data_values);

    run_guest_started_normal_32_later_completion_session_test(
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
                Some(GbaSerialMode::Normal32)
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
                        .normal_32_data(),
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

fn run_guest_started_normal_32_later_completion_full_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u32],
) {
    let expected_received_values = build_expected_normal_32_received_values(send_data_values);

    run_guest_started_normal_32_later_completion_session_test(
        thread_name,
        session_id,
        send_data_values,
        move |session, coordinated_transfer_remaining_cycle_count, machine_count| {
            for machine_index in 0..machine_count {
                session
                    .finish_serial_transfer(
                        machine_index,
                        emulation_gba_serial::GbaSerialTransferCompletion::Normal32 {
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
                "gba linked session observed an in-flight Normal32 transfer disappear before the session owner completed it"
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

fn run_guest_started_normal_8_later_completion_session_test<TestBody>(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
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
            let guest_start_bios = build_serial_control_write_test_bios(0x4082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut program_load_requests = Vec::with_capacity(send_data_values.len());
            program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios));
            for _secondary_machine_index in 1..send_data_values.len() {
                program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios));
            }
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_normal_8_port(&mut session, machine_index, *send_data_value, 0x4000);
            }

            for _step_index in 0..128 {
                let propagation_step_outcome = session.step(1).unwrap();
                if !propagation_step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
                {
                    continue;
                }

                let coordinated_transfer_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);

                assert!(
                    !propagation_step_outcome
                        .normal_link_step_outcome()
                        .completed_transfer()
                );
                for machine_index in 0..send_data_values.len() {
                    assert_eq!(
                        active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
                        coordinated_transfer_remaining_cycle_count
                    );
                }

                test_body(&mut session, coordinated_transfer_remaining_cycle_count, send_data_values.len());
                return;
            }

            panic!("expected guest execution to expose a fresh Normal8 transfer that the linked session could propagate for later completion");
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_guest_started_normal_32_later_completion_session_test<TestBody>(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u32],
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
            let guest_start_bios = build_serial_control_write_test_bios(0x5082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut program_load_requests = Vec::with_capacity(send_data_values.len());
            program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios));
            for _secondary_machine_index in 1..send_data_values.len() {
                program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios));
            }
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_normal_32_port(&mut session, machine_index, *send_data_value, 0x5000);
            }

            for _step_index in 0..128 {
                let propagation_step_outcome = session.step(1).unwrap();
                if !propagation_step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
                {
                    continue;
                }

                let coordinated_transfer_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);

                assert!(
                    !propagation_step_outcome
                        .normal_link_step_outcome()
                        .completed_transfer()
                );
                for machine_index in 0..send_data_values.len() {
                    assert_eq!(
                        active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
                        coordinated_transfer_remaining_cycle_count
                    );
                }

                test_body(&mut session, coordinated_transfer_remaining_cycle_count, send_data_values.len());
                return;
            }

            panic!("expected guest execution to expose a fresh Normal32 transfer that the linked session could propagate for later completion");
        })
        .unwrap()
        .join()
        .unwrap();
}

fn build_expected_normal_8_received_values(send_data_values: &[u8]) -> Vec<u8> {
    let mut expected_received_values = Vec::with_capacity(send_data_values.len());
    expected_received_values.push(0xFF);
    expected_received_values.extend(
        send_data_values
            .iter()
            .copied()
            .take(send_data_values.len().saturating_sub(1)),
    );
    expected_received_values
}

fn build_expected_normal_32_received_values(send_data_values: &[u32]) -> Vec<u32> {
    let mut expected_received_values = Vec::with_capacity(send_data_values.len());
    expected_received_values.push(0xFFFF_FFFF);
    expected_received_values.extend(
        send_data_values
            .iter()
            .copied()
            .take(send_data_values.len().saturating_sub(1)),
    );
    expected_received_values
}
