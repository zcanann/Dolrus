pub(super) use super::super::gba_linked_session_test_support::*;

pub(super) fn build_three_machine_prepared_multiplayer_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);

    session
}

pub(super) fn build_three_machine_active_multiplayer_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_three_machine_prepared_multiplayer_start_session(session_id);

    session.activate_secondary_multiplayer_transfer(1).unwrap();
    session.activate_secondary_multiplayer_transfer(2).unwrap();

    session
}

pub(super) fn build_four_machine_prepared_multiplayer_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
    configure_multiplayer_port(&mut session, 3, 0x4444, 0x2002);

    session
}

pub(super) fn build_four_machine_active_multiplayer_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_four_machine_prepared_multiplayer_start_session(session_id);

    session.activate_secondary_multiplayer_transfer(1).unwrap();
    session.activate_secondary_multiplayer_transfer(2).unwrap();
    session.activate_secondary_multiplayer_transfer(3).unwrap();

    session
}
