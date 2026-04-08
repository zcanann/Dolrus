use super::super::gba_linked_session_test_support::*;

#[test]
fn step_propagates_guest_started_normal_8_transfers_once_the_primary_machine_exposes_a_fresh_linked_transfer() {
    run_guest_started_normal_8_transfer_propagation_test("emulation-session-guest-start-normal-8-propagation-test", SessionId(234), &[0x11, 0x22]);
}

#[test]
fn step_propagates_guest_started_normal_32_transfers_once_the_primary_machine_exposes_a_fresh_linked_transfer() {
    run_guest_started_normal_32_transfer_propagation_test(
        "emulation-session-guest-start-normal-32-propagation-test",
        SessionId(236),
        &[0x1122_3344, 0x5566_7788],
    );
}

#[test]
fn step_propagates_guest_started_normal_8_transfers_in_three_machine_sessions_once_the_primary_machine_exposes_a_fresh_linked_transfer() {
    run_guest_started_normal_8_transfer_propagation_test(
        "emulation-session-three-machine-guest-start-normal-8-propagation-test",
        SessionId(630),
        &[0x11, 0x22, 0x33],
    );
}

#[test]
fn step_propagates_guest_started_normal_8_transfers_in_four_machine_sessions_once_the_primary_machine_exposes_a_fresh_linked_transfer() {
    run_guest_started_normal_8_transfer_propagation_test(
        "emulation-session-four-machine-guest-start-normal-8-propagation-test",
        SessionId(631),
        &[0x11, 0x22, 0x33, 0x44],
    );
}

#[test]
fn step_propagates_guest_started_normal_32_transfers_in_three_machine_sessions_once_the_primary_machine_exposes_a_fresh_linked_transfer() {
    run_guest_started_normal_32_transfer_propagation_test(
        "emulation-session-three-machine-guest-start-normal-32-propagation-test",
        SessionId(632),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC],
    );
}

#[test]
fn step_propagates_guest_started_normal_32_transfers_in_four_machine_sessions_once_the_primary_machine_exposes_a_fresh_linked_transfer() {
    run_guest_started_normal_32_transfer_propagation_test(
        "emulation-session-four-machine-guest-start-normal-32-propagation-test",
        SessionId(633),
        &[0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
    );
}

fn run_guest_started_normal_8_transfer_propagation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u8],
) {
    let send_data_by_machine = send_data_by_machine.to_vec();

    std::thread::Builder::new()
        .name(thread_name.to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x4082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = (0..send_data_by_machine.len())
                .map(|machine_index| {
                    let bios_image = if machine_index == 0 { &guest_start_bios } else { &branch_to_self_bios };

                    GbaProgramLoadRequest::new().with_bios_bytes(bios_image)
                })
                .collect::<Vec<_>>();
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

            for (machine_index, send_data) in send_data_by_machine.iter().enumerate() {
                configure_normal_8_port(&mut session, machine_index, *send_data, 0x4000);
            }

            for _step_index in 0..128 {
                let step_outcome = session.step(1).unwrap();
                if !step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
                {
                    continue;
                }

                assert!(!step_outcome.normal_link_step_outcome().completed_transfer());

                let primary_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
                let primary_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);

                for (machine_index, send_data) in send_data_by_machine.iter().enumerate() {
                    assert_eq!(
                        session
                            .machine(machine_index)
                            .unwrap()
                            .active_serial_transfer()
                            .unwrap(),
                        Some(GbaSerialTransferRequest::Normal8 {
                            send_data: *send_data,
                            remaining_cycle_count: primary_remaining_cycle_count,
                            total_cycle_count: primary_cycle_count,
                        })
                    );
                }
                return;
            }

            panic!(
                "expected guest execution to expose a fresh {:?} transfer that the linked session could propagate",
                GbaSerialMode::Normal8
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_guest_started_normal_32_transfer_propagation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_by_machine: &[u32],
) {
    let send_data_by_machine = send_data_by_machine.to_vec();

    std::thread::Builder::new()
        .name(thread_name.to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x5082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = (0..send_data_by_machine.len())
                .map(|machine_index| {
                    let bios_image = if machine_index == 0 { &guest_start_bios } else { &branch_to_self_bios };

                    GbaProgramLoadRequest::new().with_bios_bytes(bios_image)
                })
                .collect::<Vec<_>>();
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

            for (machine_index, send_data) in send_data_by_machine.iter().enumerate() {
                configure_normal_32_port(&mut session, machine_index, *send_data, 0x5000);
            }

            for _step_index in 0..512 {
                let step_outcome = session.step(1).unwrap();
                if !step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
                {
                    continue;
                }

                assert!(!step_outcome.normal_link_step_outcome().completed_transfer());

                let primary_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
                let primary_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);

                for (machine_index, send_data) in send_data_by_machine.iter().enumerate() {
                    assert_eq!(
                        session
                            .machine(machine_index)
                            .unwrap()
                            .active_serial_transfer()
                            .unwrap(),
                        Some(GbaSerialTransferRequest::Normal32 {
                            send_data: *send_data,
                            remaining_cycle_count: primary_remaining_cycle_count,
                            total_cycle_count: primary_cycle_count,
                        })
                    );
                }
                return;
            }

            panic!(
                "expected guest execution to expose a fresh {:?} transfer that the linked session could propagate",
                GbaSerialMode::Normal32
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
