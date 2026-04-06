use super::super::gba_linked_session_test_support::*;

#[test]
fn step_coordinates_normal_8_transfers_across_attached_machines() {
    let session_id = SessionId(27);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);

    let step_outcome = session.step(64).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 3);
    assert!(
        step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_mode(),
        Some(GbaSerialMode::Normal8)
    );
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );
    for machine_index in 0..3 {
        assert!(
            step_outcome
                .machine_step_outcome(machine_index)
                .unwrap()
                .serial_step_outcome()
                .advanced_transfer()
        );
    }

    assert_normal_8_received_data(&session, &[0xFF, 0x11, 0x22]);
}

#[test]
fn step_coordinates_normal_8_transfers_across_four_attached_machines() {
    let session_id = SessionId(148);
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
    configure_normal_8_port(&mut session, 3, 0x44, 0x4000);

    let step_outcome = session.step(64).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 4);
    assert!(
        step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_mode(),
        Some(GbaSerialMode::Normal8)
    );
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );
    for machine_index in 0..4 {
        assert!(
            step_outcome
                .machine_step_outcome(machine_index)
                .unwrap()
                .serial_step_outcome()
                .advanced_transfer()
        );
    }

    assert_normal_8_received_data(&session, &[0xFF, 0x11, 0x22, 0x33]);
}

#[test]
fn step_coordinates_normal_32_transfers_across_attached_machines() {
    let session_id = SessionId(28);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);

    let step_outcome = session.step(256).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 3);
    assert!(
        step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_mode(),
        Some(GbaSerialMode::Normal32)
    );
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );

    assert_normal_32_received_data(&session, &[0xFFFF_FFFF, 0x1122_3344, 0x5566_7788]);
}

#[test]
fn step_coordinates_normal_32_transfers_across_four_attached_machines() {
    let session_id = SessionId(149);
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
    configure_normal_32_port(&mut session, 3, 0xDDEE_F011, 0x5000);

    let step_outcome = session.step(256).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 4);
    assert!(
        step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_mode(),
        Some(GbaSerialMode::Normal32)
    );
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );

    assert_normal_32_received_data(&session, &[0xFFFF_FFFF, 0x1122_3344, 0x5566_7788, 0x99AA_BBCC]);
}

fn assert_normal_8_received_data(
    session: &GbaLinkedSession,
    expected_received_data: &[u8],
) {
    for (machine_index, expected_data) in expected_received_data.iter().enumerate() {
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .normal_8_data(),
            *expected_data
        );
    }

    assert_all_normal_transfers_cleared(session, expected_received_data.len());
}

fn assert_normal_32_received_data(
    session: &GbaLinkedSession,
    expected_received_data: &[u32],
) {
    for (machine_index, expected_data) in expected_received_data.iter().enumerate() {
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .serial_port_state()
                .unwrap()
                .normal_32_data(),
            *expected_data
        );
    }

    assert_all_normal_transfers_cleared(session, expected_received_data.len());
}

fn assert_all_normal_transfers_cleared(
    session: &GbaLinkedSession,
    machine_count: usize,
) {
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
}
