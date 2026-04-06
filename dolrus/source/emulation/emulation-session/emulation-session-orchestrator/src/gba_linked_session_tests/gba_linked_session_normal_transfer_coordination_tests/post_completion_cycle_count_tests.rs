use super::super::gba_linked_session_test_support::*;

#[test]
fn step_surfaces_post_completion_cycle_counts_for_linked_normal_32_transfers() {
    run_linked_normal_transfer_post_completion_cycle_count_test(SessionId(101), 2, GbaSerialMode::Normal32, |session| {
        configure_normal_32_port(session, 0, 0x1122_3344, 0x5082);
        configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
    });
}

#[test]
fn step_surfaces_post_completion_cycle_counts_for_four_machine_linked_normal_8_transfers() {
    run_linked_normal_transfer_post_completion_cycle_count_test(SessionId(154), 4, GbaSerialMode::Normal8, |session| {
        configure_normal_8_port(session, 0, 0x11, 0x4082);
        configure_normal_8_port(session, 1, 0x22, 0x4000);
        configure_normal_8_port(session, 2, 0x33, 0x4000);
        configure_normal_8_port(session, 3, 0x44, 0x4000);
    });
}

#[test]
fn step_surfaces_post_completion_cycle_counts_for_four_machine_linked_normal_32_transfers() {
    run_linked_normal_transfer_post_completion_cycle_count_test(SessionId(155), 4, GbaSerialMode::Normal32, |session| {
        configure_normal_32_port(session, 0, 0x1122_3344, 0x5082);
        configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
        configure_normal_32_port(session, 2, 0x99AA_BBCC, 0x5000);
        configure_normal_32_port(session, 3, 0xDDEE_F011, 0x5000);
    });
}

fn run_linked_normal_transfer_post_completion_cycle_count_test(
    session_id: SessionId,
    machine_count: usize,
    transfer_mode: GbaSerialMode,
    configure_ports: impl FnOnce(&mut GbaLinkedSession),
) {
    let mut session = GbaLinkedSession::new(session_id, machine_count).unwrap();
    configure_ports(&mut session);

    let total_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), transfer_mode);
    let step_outcome = session.step(total_cycle_count + 3).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), machine_count);
    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_mode(),
        Some(transfer_mode)
    );
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(3)
    );
    for machine_index in 0..machine_count {
        assert_eq!(
            step_outcome
                .machine_step_outcome(machine_index)
                .unwrap()
                .serial_step_outcome()
                .transfer_ready_post_event_cycle_count(),
            Some(3)
        );
    }
}
