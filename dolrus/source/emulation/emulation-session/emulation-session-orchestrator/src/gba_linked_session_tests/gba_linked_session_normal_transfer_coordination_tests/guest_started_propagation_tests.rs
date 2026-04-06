use super::super::gba_linked_session_test_support::*;

#[test]
fn step_propagates_guest_started_normal_8_transfers_once_the_primary_machine_exposes_a_fresh_linked_transfer() {
    run_guest_started_normal_transfer_propagation_test(
        "emulation-session-guest-start-normal-8-propagation-test",
        SessionId(234),
        GbaSerialMode::Normal8,
        0x4082,
        |session| {
            configure_normal_8_port(session, 0, 0x11, 0x4000);
            configure_normal_8_port(session, 1, 0x22, 0x4000);
        },
    );
}

#[test]
fn step_propagates_guest_started_normal_32_transfers_once_the_primary_machine_exposes_a_fresh_linked_transfer() {
    run_guest_started_normal_transfer_propagation_test(
        "emulation-session-guest-start-normal-32-propagation-test",
        SessionId(236),
        GbaSerialMode::Normal32,
        0x5082,
        |session| {
            configure_normal_32_port(session, 0, 0x1122_3344, 0x5000);
            configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
        },
    );
}

fn run_guest_started_normal_transfer_propagation_test(
    thread_name: &str,
    session_id: SessionId,
    transfer_mode: GbaSerialMode,
    guest_start_control_value: u16,
    configure_ports: impl FnOnce(&mut GbaLinkedSession) + Send + 'static,
) {
    std::thread::Builder::new()
        .name(thread_name.to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(guest_start_control_value);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_ports(&mut session);

            for _step_index in 0..128 {
                let step_outcome = session.step(1).unwrap();
                if !step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
                {
                    continue;
                }

                assert!(!step_outcome.normal_link_step_outcome().completed_transfer());

                let primary_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), transfer_mode);
                let secondary_cycle_count = active_normal_cycle_count(session.machine(1).unwrap(), transfer_mode);

                assert_eq!(primary_cycle_count, secondary_cycle_count);
                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(0).unwrap(), transfer_mode),
                    active_normal_remaining_cycle_count(session.machine(1).unwrap(), transfer_mode)
                );
                return;
            }

            panic!(
                "expected guest execution to expose a fresh {:?} transfer that the linked session could propagate",
                transfer_mode
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
