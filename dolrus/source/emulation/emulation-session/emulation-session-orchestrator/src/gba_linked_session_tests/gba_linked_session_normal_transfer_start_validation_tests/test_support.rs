pub(super) use super::super::gba_linked_session_test_support::*;

pub(super) fn build_three_machine_prepared_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);

    session
}

pub(super) fn build_three_machine_active_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_three_machine_prepared_normal_8_start_session(session_id);

    session.activate_secondary_normal_transfer(1, 64).unwrap();
    session.activate_secondary_normal_transfer(2, 64).unwrap();

    session
}

pub(super) fn build_four_machine_prepared_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
    configure_normal_8_port(&mut session, 3, 0x44, 0x4000);

    session
}

pub(super) fn build_four_machine_active_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_four_machine_prepared_normal_8_start_session(session_id);

    session.activate_secondary_normal_transfer(1, 64).unwrap();
    session.activate_secondary_normal_transfer(2, 64).unwrap();
    session.activate_secondary_normal_transfer(3, 64).unwrap();

    session
}

pub(super) fn build_three_machine_prepared_normal_32_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);

    session
}

pub(super) fn build_four_machine_prepared_normal_32_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
    configure_normal_32_port(&mut session, 3, 0xDDEE_FF00, 0x5000);

    session
}
