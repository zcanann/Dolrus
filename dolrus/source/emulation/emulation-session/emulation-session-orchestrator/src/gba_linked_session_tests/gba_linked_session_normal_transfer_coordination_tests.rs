mod guest_started_later_completion_normal_32_tests;
mod guest_started_later_completion_normal_8_tests;
mod guest_started_later_completion_test_matrix;
mod guest_started_later_completion_tests;

use super::gba_linked_session_test_support::*;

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
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x33
    );
    for machine_index in 0..4 {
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
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x5566_7788
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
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
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x5566_7788
    );
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x99AA_BBCC
    );
    for machine_index in 0..4 {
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

#[test]
fn step_completes_normal_8_transfers_that_are_already_active_before_tracking() {
    let session_id = SessionId(137);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
    session.activate_secondary_normal_transfer(1, 64).unwrap();
    session.activate_secondary_normal_transfer(2, 64).unwrap();

    let step_outcome = session.step(64).unwrap();

    assert!(
        !step_outcome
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
fn step_completes_four_machine_normal_8_transfers_that_are_already_active_before_tracking() {
    let session_id = SessionId(151);
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
    configure_normal_8_port(&mut session, 3, 0x44, 0x4000);
    session.activate_secondary_normal_transfer(1, 64).unwrap();
    session.activate_secondary_normal_transfer(2, 64).unwrap();
    session.activate_secondary_normal_transfer(3, 64).unwrap();

    let step_outcome = session.step(64).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 4);
    assert!(
        !step_outcome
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
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x33
    );
    for machine_index in 0..4 {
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

#[test]
fn step_completes_normal_8_transfers_that_are_already_ready_before_tracking() {
    let session_id = SessionId(138);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
    session.activate_secondary_normal_transfer(1, 64).unwrap();
    session.activate_secondary_normal_transfer(2, 64).unwrap();

    assert!(session.advance_serial_transfer_cycles(0, 64).unwrap());
    assert!(session.advance_serial_transfer_cycles(1, 64).unwrap());
    assert!(session.advance_serial_transfer_cycles(2, 64).unwrap());

    let step_outcome = session.step(0).unwrap();

    assert!(
        !step_outcome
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
fn step_completes_four_machine_normal_8_transfers_that_are_already_ready_before_tracking() {
    let session_id = SessionId(152);
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
    configure_normal_8_port(&mut session, 3, 0x44, 0x4000);
    session.activate_secondary_normal_transfer(1, 64).unwrap();
    session.activate_secondary_normal_transfer(2, 64).unwrap();
    session.activate_secondary_normal_transfer(3, 64).unwrap();

    assert!(session.advance_serial_transfer_cycles(0, 64).unwrap());
    assert!(session.advance_serial_transfer_cycles(1, 64).unwrap());
    assert!(session.advance_serial_transfer_cycles(2, 64).unwrap());
    assert!(session.advance_serial_transfer_cycles(3, 64).unwrap());

    let step_outcome = session.step(0).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 4);
    assert!(
        !step_outcome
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
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x33
    );
    for machine_index in 0..4 {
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

#[test]
fn step_completes_normal_32_transfers_that_are_already_active_before_tracking() {
    let session_id = SessionId(139);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
    session.activate_secondary_normal_transfer(1, 256).unwrap();
    session.activate_secondary_normal_transfer(2, 256).unwrap();

    let step_outcome = session.step(256).unwrap();

    assert!(
        !step_outcome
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
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x5566_7788
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_completes_four_machine_normal_32_transfers_that_are_already_active_before_tracking() {
    let session_id = SessionId(153);
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
    configure_normal_32_port(&mut session, 3, 0xDDEE_F011, 0x5000);
    session.activate_secondary_normal_transfer(1, 256).unwrap();
    session.activate_secondary_normal_transfer(2, 256).unwrap();
    session.activate_secondary_normal_transfer(3, 256).unwrap();

    let step_outcome = session.step(256).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 4);
    assert!(
        !step_outcome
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
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x5566_7788
    );
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x99AA_BBCC
    );
    for machine_index in 0..4 {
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

#[test]
fn step_completes_normal_32_transfers_that_are_already_ready_before_tracking() {
    let session_id = SessionId(140);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
    session.activate_secondary_normal_transfer(1, 256).unwrap();
    session.activate_secondary_normal_transfer(2, 256).unwrap();

    assert!(session.advance_serial_transfer_cycles(0, 256).unwrap());
    assert!(session.advance_serial_transfer_cycles(1, 256).unwrap());
    assert!(session.advance_serial_transfer_cycles(2, 256).unwrap());

    let step_outcome = session.step(0).unwrap();

    assert!(
        !step_outcome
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
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x5566_7788
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_completes_four_machine_normal_32_transfers_that_are_already_ready_before_tracking() {
    let session_id = SessionId(154);
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
    configure_normal_32_port(&mut session, 3, 0xDDEE_F011, 0x5000);
    session.activate_secondary_normal_transfer(1, 256).unwrap();
    session.activate_secondary_normal_transfer(2, 256).unwrap();
    session.activate_secondary_normal_transfer(3, 256).unwrap();

    assert!(session.advance_serial_transfer_cycles(0, 256).unwrap());
    assert!(session.advance_serial_transfer_cycles(1, 256).unwrap());
    assert!(session.advance_serial_transfer_cycles(2, 256).unwrap());
    assert!(session.advance_serial_transfer_cycles(3, 256).unwrap());

    let step_outcome = session.step(0).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 4);
    assert!(
        !step_outcome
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
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x5566_7788
    );
    assert_eq!(
        session
            .machine(3)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x99AA_BBCC
    );
    for machine_index in 0..4 {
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

#[test]
fn step_surfaces_post_completion_cycle_counts_for_linked_normal_32_transfers() {
    let session_id = SessionId(101);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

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
fn step_surfaces_post_completion_cycle_counts_for_four_machine_linked_normal_8_transfers() {
    let session_id = SessionId(154);
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
    configure_normal_8_port(&mut session, 3, 0x44, 0x4000);

    let step_outcome = session.step(67).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 4);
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
        Some(3)
    );
    for machine_index in 0..4 {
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

#[test]
fn step_surfaces_post_completion_cycle_counts_for_four_machine_linked_normal_32_transfers() {
    let session_id = SessionId(155);
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
    configure_normal_32_port(&mut session, 3, 0xDDEE_F011, 0x5000);

    let step_outcome = session.step(259).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 4);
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
        Some(3)
    );
    for machine_index in 0..4 {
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

#[test]
fn step_consumes_post_completion_cycles_for_linked_normal_8_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-normal-8-serial-irq-timing-test",
        SessionId(104),
        2,
        GbaSerialMode::Normal8,
        |session| {
            configure_normal_8_port(session, 0, 0x11, 0x4082);
            configure_normal_8_port(session, 1, 0x22, 0x4000);
        },
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_linked_normal_32_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-normal-32-serial-irq-timing-test",
        SessionId(105),
        2,
        GbaSerialMode::Normal32,
        |session| {
            configure_normal_32_port(session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
        },
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_four_machine_linked_normal_8_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-four-machine-normal-8-serial-irq-timing-test",
        SessionId(156),
        4,
        GbaSerialMode::Normal8,
        |session| {
            configure_normal_8_port(session, 0, 0x11, 0x4082);
            configure_normal_8_port(session, 1, 0x22, 0x4000);
            configure_normal_8_port(session, 2, 0x33, 0x4000);
            configure_normal_8_port(session, 3, 0x44, 0x4000);
        },
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_three_machine_linked_normal_8_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-three-machine-normal-8-serial-irq-timing-test",
        SessionId(144),
        3,
        GbaSerialMode::Normal8,
        |session| {
            configure_normal_8_port(session, 0, 0x11, 0x4082);
            configure_normal_8_port(session, 1, 0x22, 0x4000);
            configure_normal_8_port(session, 2, 0x33, 0x4000);
        },
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_four_machine_linked_normal_32_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-four-machine-normal-32-serial-irq-timing-test",
        SessionId(157),
        4,
        GbaSerialMode::Normal32,
        |session| {
            configure_normal_32_port(session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(session, 2, 0x99AA_BBCC, 0x5000);
            configure_normal_32_port(session, 3, 0xDDEE_F011, 0x5000);
        },
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_three_machine_linked_normal_32_serial_irqs() {
    run_linked_normal_serial_irq_timing_test(
        "emulation-session-three-machine-normal-32-serial-irq-timing-test",
        SessionId(145),
        3,
        GbaSerialMode::Normal32,
        |session| {
            configure_normal_32_port(session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(session, 2, 0x99AA_BBCC, 0x5000);
        },
    );
}

fn run_linked_normal_serial_irq_timing_test(
    thread_name: &str,
    session_id: SessionId,
    machine_count: usize,
    transfer_mode: GbaSerialMode,
    configure_ports: impl FnOnce(&mut GbaLinkedSession) + Send + 'static,
) {
    std::thread::Builder::new()
        .name(thread_name.to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let bios_bytes = build_serial_irq_timing_test_bios();
            let program_load_requests = vec![GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes); machine_count];
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

            session.step(64).unwrap();
            for machine_index in 0..machine_count {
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

            configure_ports(&mut session);

            let total_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), transfer_mode);
            let transfer_step_outcome = session.step(total_cycle_count + 3).unwrap();

            assert_eq!(transfer_step_outcome.machine_step_outcomes().len(), machine_count);
            assert!(
                transfer_step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
            );
            assert!(
                transfer_step_outcome
                    .normal_link_step_outcome()
                    .completed_transfer()
            );
            assert_eq!(
                transfer_step_outcome
                    .normal_link_step_outcome()
                    .completed_transfer_mode(),
                Some(transfer_mode)
            );
            assert_eq!(
                transfer_step_outcome
                    .normal_link_step_outcome()
                    .completed_transfer_post_event_cycle_count(),
                Some(3)
            );
            for machine_index in 0..machine_count {
                assert_eq!(
                    transfer_step_outcome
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

            for machine_index in 0..machine_count {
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
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_propagates_guest_started_normal_8_transfers_once_the_primary_machine_exposes_a_fresh_linked_transfer() {
    std::thread::Builder::new()
        .name("emulation-session-guest-start-normal-8-propagation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(234);
            let guest_start_bios = build_serial_control_write_test_bios(0x4082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_normal_8_port(&mut session, 0, 0x11, 0x4000);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

            for _step_index in 0..128 {
                let step_outcome = session.step(1).unwrap();
                if !step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
                {
                    continue;
                }

                assert!(!step_outcome.normal_link_step_outcome().completed_transfer());
                let machine_0_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
                let machine_1_cycle_count = active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8);

                assert_eq!(machine_0_cycle_count, machine_1_cycle_count);
                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
                    active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8)
                );
                return;
            }

            panic!("expected guest execution to expose a fresh Normal8 transfer that the linked session could propagate");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_propagates_guest_started_normal_32_transfers_once_the_primary_machine_exposes_a_fresh_linked_transfer() {
    std::thread::Builder::new()
        .name("emulation-session-guest-start-normal-32-propagation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(236);
            let guest_start_bios = build_serial_control_write_test_bios(0x5082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5000);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

            for _step_index in 0..128 {
                let step_outcome = session.step(1).unwrap();
                if !step_outcome
                    .normal_link_step_outcome()
                    .propagated_primary_transfer_start()
                {
                    continue;
                }

                assert!(!step_outcome.normal_link_step_outcome().completed_transfer());
                let machine_0_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);
                let machine_1_cycle_count = active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32);

                assert_eq!(machine_0_cycle_count, machine_1_cycle_count);
                assert_eq!(
                    active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32),
                    active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32)
                );
                return;
            }

            panic!("expected guest execution to expose a fresh Normal32 transfer that the linked session could propagate");
        })
        .unwrap()
        .join()
        .unwrap();
}
