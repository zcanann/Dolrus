use super::gba_linked_session_test_support::*;

#[test]
fn single_machine_session_does_not_require_a_conservative_cross_machine_window() {
    let session = GbaLinkedSession::new(SessionId(311), 1).unwrap();

    assert!(!session.requires_conservative_step_window().unwrap());
    assert_eq!(session.quiet_step_window_cycle_limit().unwrap(), Some(u32::MAX));
}

#[test]
fn multi_machine_idle_multiplayer_session_reports_a_serial_start_deadline_limit() {
    let mut session = GbaLinkedSession::new(SessionId(312), 4).unwrap();
    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2000);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2000);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2000);
    configure_multiplayer_port(&mut session, 3, 0x4444, 0x2000);

    assert!(!session.requires_conservative_step_window().unwrap());
    assert_eq!(session.quiet_step_window_cycle_limit().unwrap(), Some(125_828));
}

#[test]
fn short_serial_start_deadline_still_counts_as_a_proven_limit() {
    let mut session = GbaLinkedSession::new(SessionId(314), 2).unwrap();
    configure_normal_8_port(&mut session, 0, 0x11, 0x4000);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

    assert!(!session.requires_conservative_step_window().unwrap());
    assert_eq!(session.quiet_step_window_cycle_limit().unwrap(), Some(511));
}

#[test]
fn pending_joybus_host_work_requires_a_conservative_window() {
    let mut session = GbaLinkedSession::new(SessionId(313), 2).unwrap();
    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

    assert!(session.requires_conservative_step_window().unwrap());
    assert_eq!(session.quiet_step_window_cycle_limit().unwrap(), None);
}
