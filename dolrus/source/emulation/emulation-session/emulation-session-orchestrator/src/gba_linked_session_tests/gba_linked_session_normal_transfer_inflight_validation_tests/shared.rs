use super::super::gba_linked_session_test_support::*;

pub(super) fn build_two_machine_normal_8_zero_cycle_propagated_validation_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    session
}

pub(super) fn build_two_machine_normal_32_zero_cycle_propagated_validation_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

    let propagation_step_outcome = session.step(0).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    session
}

pub(super) fn build_two_machine_normal_8_inflight_validation_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    session.step(1).unwrap();

    session
}

pub(super) fn build_two_machine_normal_32_inflight_validation_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    session.step(1).unwrap();

    session
}

pub(super) fn build_two_machine_active_normal_32_start_tracking_validation_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    session.activate_secondary_normal_transfer(1, 256).unwrap();

    session
}
