use super::gba_linked_session_test_support::*;

#[test]
fn single_machine_session_does_not_require_a_conservative_cross_machine_window() {
    let session = GbaLinkedSession::new(SessionId(311), 1).unwrap();

    assert!(!session.requires_conservative_step_window().unwrap());
}

#[test]
fn multi_machine_session_stays_conservative_until_serial_start_deadlines_exist() {
    let session = GbaLinkedSession::new(SessionId(312), 4).unwrap();

    assert!(session.requires_conservative_step_window().unwrap());
}

#[test]
fn pending_joybus_host_work_requires_a_conservative_window() {
    let mut session = GbaLinkedSession::new(SessionId(313), 2).unwrap();
    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

    assert!(session.requires_conservative_step_window().unwrap());
}
