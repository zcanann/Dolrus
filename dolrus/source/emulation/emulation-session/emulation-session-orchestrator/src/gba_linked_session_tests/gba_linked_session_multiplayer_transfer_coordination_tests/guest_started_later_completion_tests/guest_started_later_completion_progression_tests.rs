use super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_test_common::*;

#[test]
fn step_propagates_guest_started_multiplayer_transfers_once_machine_0_exposes_a_fresh_master_transfer() {
    std::thread::Builder::new()
        .name("emulation-session-guest-start-multiplayer-propagation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(235);
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2000);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2000);

            for _step_index in 0..128 {
                let step_outcome = session.step(1).unwrap();
                if !step_outcome
                    .multiplayer_link_step_outcome()
                    .propagated_master_transfer_start()
                {
                    continue;
                }

                let machine_0_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
                let machine_1_cycle_count = active_multiplayer_cycle_count(session.machine(1).unwrap());

                assert!(
                    !step_outcome
                        .multiplayer_link_step_outcome()
                        .completed_transfer()
                );
                assert_eq!(machine_0_cycle_count, machine_1_cycle_count);
                assert_eq!(
                    active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
                    active_multiplayer_remaining_cycle_count(session.machine(1).unwrap())
                );
                return;
            }

            panic!("expected guest execution to expose a fresh multiplayer master transfer that the linked session could propagate");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_keeps_guest_started_multiplayer_transfers_pending_when_machine_step_budget_exceeds_transfer_cycles() {
    std::thread::Builder::new()
        .name("emulation-session-guest-start-multiplayer-same-step-budget-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(241);
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_multiplayer_port(&mut session, 0, 0x1111, 0x2000);
            configure_multiplayer_port(&mut session, 1, 0x2222, 0x2000);

            let step_outcome = session.step(20_000).unwrap();
            let machine_0_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
            let machine_1_cycle_count = active_multiplayer_cycle_count(session.machine(1).unwrap());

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
            assert_eq!(machine_0_cycle_count, machine_1_cycle_count);
            assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()), machine_0_cycle_count);
            assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()), machine_1_cycle_count);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_completes_guest_started_multiplayer_transfers_on_a_later_session_owned_step() {
    run_guest_started_multiplayer_later_completion_test(
        "emulation-session-guest-start-multiplayer-later-completion-test",
        SessionId(242),
        &[0x1111, 0x2222],
        &[0x1111, 0x2222, 0xFFFF, 0xFFFF],
    );
}

#[test]
fn step_completes_three_machine_guest_started_multiplayer_transfers_on_a_later_session_owned_step() {
    run_guest_started_multiplayer_later_completion_test(
        "emulation-session-three-machine-guest-start-multiplayer-later-completion-test",
        SessionId(243),
        &[0x1111, 0x2222, 0x3333],
        &[0x1111, 0x2222, 0x3333, 0xFFFF],
    );
}

#[test]
fn step_completes_four_machine_guest_started_multiplayer_transfers_on_a_later_session_owned_step() {
    run_guest_started_multiplayer_later_completion_test(
        "emulation-session-four-machine-guest-start-multiplayer-later-completion-test",
        SessionId(244),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        &[0x1111, 0x2222, 0x3333, 0x4444],
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_guest_started_multiplayer_serial_irqs() {
    run_guest_started_multiplayer_serial_irq_timing_test(
        "emulation-session-guest-start-multiplayer-serial-irq-timing-test",
        SessionId(387),
        &[0x1111, 0x2222],
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_three_machine_guest_started_multiplayer_serial_irqs() {
    run_guest_started_multiplayer_serial_irq_timing_test(
        "emulation-session-three-machine-guest-start-multiplayer-serial-irq-timing-test",
        SessionId(388),
        &[0x1111, 0x2222, 0x3333],
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_four_machine_guest_started_multiplayer_serial_irqs() {
    run_guest_started_multiplayer_serial_irq_timing_test(
        "emulation-session-four-machine-guest-start-multiplayer-serial-irq-timing-test",
        SessionId(389),
        &[0x1111, 0x2222, 0x3333, 0x4444],
    );
}
