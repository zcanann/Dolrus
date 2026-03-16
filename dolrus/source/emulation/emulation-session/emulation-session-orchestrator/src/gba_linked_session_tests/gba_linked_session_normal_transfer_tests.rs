use super::gba_linked_session_test_support::*;

#[test]
fn step_coordinates_normal_8_transfers_across_attached_machines() {
    let session_id = SessionId(27);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);
    configure_normal_8_secondary_port(session.machine_mut(2).unwrap(), 0x33, 0x4000);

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
    assert!(
        step_outcome
            .machine_step_outcome(0)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );
    assert!(
        step_outcome
            .machine_step_outcome(1)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );
    assert!(
        step_outcome
            .machine_step_outcome(2)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );

    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0xFF
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x11
    );
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x22
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_coordinates_normal_32_transfers_across_attached_machines() {
    let session_id = SessionId(28);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);

    let step_outcome = session.step(256).unwrap();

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
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0xFFFF_FFFF
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x1122_3344
    );
}

#[test]
fn step_surfaces_post_completion_cycle_counts_for_linked_normal_32_transfers() {
    let session_id = SessionId(101);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);

    let step_outcome = session.step(259).unwrap();

    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(3)
    );
    assert_eq!(
        step_outcome
            .machine_step_outcome(0)
            .unwrap()
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(3)
    );
    assert_eq!(
        step_outcome
            .machine_step_outcome(1)
            .unwrap()
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(3)
    );
}

#[test]
fn step_rejects_normal_transfer_mode_mismatches_before_machine_state_advances() {
    let session_id = SessionId(29);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x55, 0x4000);

    let step_error = session.step(128).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot coordinate an active Normal32 transfer because machine 1 is configured for Normal8"
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal32 {
            send_data: 0x1122_3344,
            remaining_cycle_count: 256,
            total_cycle_count: 256,
        })
    );
}

#[test]
fn step_rejects_secondary_started_normal_transfers_before_machine_state_advances() {
    let session_id = SessionId(30);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_secondary_port(session.machine_mut(0).unwrap(), 0x11, 0x4000);
    configure_normal_8_primary_port(session.machine_mut(1).unwrap(), 0x22, 0x4082);

    let step_error = session.step(64).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a linked Normal8 transfer because machine 1 became active before machine 0"
    );
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x22,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
}
