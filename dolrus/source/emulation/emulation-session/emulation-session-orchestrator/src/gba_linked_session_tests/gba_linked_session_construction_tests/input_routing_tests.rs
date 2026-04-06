use super::super::gba_linked_session_test_support::*;

#[test]
fn set_pressed_keys_routes_to_the_requested_console_only() {
    let session_id = SessionId(96);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session.write_key_control(1, 0x4000 | 0x0001).unwrap();

    assert!(!session.set_pressed_keys(0, 0x0001).unwrap());
    assert!(session.set_pressed_keys(1, 0x0001).unwrap());
}
