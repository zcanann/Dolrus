use super::gba_linked_session_test_support::*;

#[test]
fn session_can_execute_pending_joybus_host_commands_and_then_step_normally() {
    let session_id = SessionId(39);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .set_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
        .unwrap();

    let request = session.pending_joybus_host_command_requests().unwrap()[0];
    let serviced_command = session.execute_pending_joybus_host_command(request).unwrap();
    let step_outcome = session.step(0).unwrap();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        expect_game_boy_player_serviced_command(serviced_command).request(),
        expect_game_boy_player_request(request)
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(serviced_command).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
    );
    assert!(!step_outcome.blocked_on_joybus_host_work());
    assert!(step_outcome.pending_joybus_host_command_requests().is_empty());
    assert_eq!(step_outcome.machine_step_outcomes().len(), 2);
    assert_eq!(joybus_state.joybus_control(), 0x0044);
    assert_eq!(joybus_state.joybus_status(), 0x0030);
    assert_eq!(joybus_state.pending_joybus_host_command(), None);
    assert!(
        session
            .pending_joybus_host_command_requests()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn session_can_execute_pending_game_boy_player_joybus_command_packets_and_then_step_normally() {
    let session_id = SessionId(43);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .set_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
        .unwrap();

    let request = expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]);
    let (encoded_command, command_len) = request.pending_command().command().encode();
    let (encoded_response, response_len) = session
        .execute_pending_game_boy_player_joybus_command_packet(request, &encoded_command[..command_len])
        .unwrap();
    let step_outcome = session.step(0).unwrap();

    assert_eq!(&encoded_response[..response_len], &[0x44, 0x33, 0x22, 0x11, 0x38]);
    assert!(!step_outcome.blocked_on_joybus_host_work());
    assert!(step_outcome.pending_joybus_host_command_requests().is_empty());
    assert_eq!(step_outcome.machine_step_outcomes().len(), 2);
}

#[test]
fn session_rejects_mismatched_pending_game_boy_player_joybus_packets_without_consuming_host_work() {
    let session_id = SessionId(44);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

    let request = expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]);
    let packet_error = session
        .execute_pending_game_boy_player_joybus_command_packet(request, &[0x00])
        .unwrap_err();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        packet_error.message(),
        "expected pending Game Boy Player JoyBus command Transfer, but received Poll"
    );
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
    assert_eq!(session.pending_joybus_host_command_requests().unwrap().len(), 1);
}

#[test]
fn session_rejects_stale_pending_game_boy_player_joybus_requests_after_host_work_is_serviced() {
    let session_id = SessionId(45);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

    let request = expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]);
    let (encoded_command, command_len) = request.pending_command().command().encode();

    session
        .execute_pending_game_boy_player_joybus_command(request, request.pending_command().command())
        .unwrap();

    let request_error = session
        .execute_pending_game_boy_player_joybus_command_packet(request, &encoded_command[..command_len])
        .unwrap_err();

    assert_eq!(
        request_error.message(),
        "gba linked session pending JoyBus host command for console 0 was cleared while servicing Transfer"
    );
    assert!(
        session
            .pending_joybus_host_command_requests()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn session_rejects_pending_game_boy_player_joybus_requests_if_transfer_payload_changes_before_service() {
    let session_id = SessionId(46);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

    let request = expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]);

    session
        .write_serial_joybus_transmit_data(0, 0x5566_7788)
        .unwrap();

    let request_error = session
        .execute_pending_game_boy_player_joybus_command(request, request.pending_command().command())
        .unwrap_err();
    let step_outcome = session.step(0).unwrap();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        request_error.message(),
        "gba linked session pending JoyBus host command for console 0 changed JoyBus transfer payload from 0x11223344 to 0x55667788 before the request was serviced"
    );
    assert!(step_outcome.blocked_on_joybus_host_work());
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
    assert_eq!(joybus_state.joybus_transmit_data(), 0x5566_7788);
    assert_ne!(
        expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]),
        request
    );
}

#[test]
fn session_rejects_pending_game_boy_player_joybus_requests_if_joybus_control_changes_before_service() {
    let session_id = SessionId(47);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

    let request = expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]);

    session.write_serial_joybus_control(0, 0x0040).unwrap();

    let request_error = session
        .execute_pending_game_boy_player_joybus_command(request, request.pending_command().command())
        .unwrap_err();
    let step_outcome = session.step(0).unwrap();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        request_error.message(),
        "gba linked session pending JoyBus host command for console 0 changed JoyBus control from 0x0000 to 0x0040 before the request was serviced"
    );
    assert!(step_outcome.blocked_on_joybus_host_work());
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
    assert_eq!(joybus_state.joybus_control(), 0x0040);
    assert_eq!(session.pending_joybus_host_command_requests().unwrap().len(), 1);
}

#[test]
fn session_rejects_pending_game_boy_player_joybus_requests_if_joybus_status_changes_before_service() {
    let session_id = SessionId(48);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

    let request = expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]);

    session.write_game_boy_player_joybus_status(0, 0x0030).unwrap();

    let request_error = session
        .execute_pending_game_boy_player_joybus_command(request, request.pending_command().command())
        .unwrap_err();
    let step_outcome = session.step(0).unwrap();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        request_error.message(),
        "gba linked session pending JoyBus host command for console 0 changed JoyBus status from 0x0008 to 0x0038 before the request was serviced"
    );
    assert!(step_outcome.blocked_on_joybus_host_work());
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
    assert_eq!(joybus_state.joybus_status(), 0x0038);
    assert_ne!(
        expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]),
        request
    );
}

#[test]
fn session_rejects_pending_game_boy_player_joybus_requests_from_a_different_session() {
    let session_id = SessionId(105);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

    let request = expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]);
    let forged_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
        ConsoleHandle::new(SessionId(999), 0, ConsoleKind::GameBoyAdvance),
        GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0000, 0x0008, 0x1122_3344),
    );

    let request_error = session
        .execute_pending_game_boy_player_joybus_command(forged_request, request.pending_command().command())
        .unwrap_err();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        request_error.message(),
        "gba linked session expected pending JoyBus host command for session 105 GameBoyAdvance console 0, but received session 999 GameBoyAdvance console 0"
    );
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
    assert_eq!(
        expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]),
        request
    );
}

#[test]
fn session_rejects_pending_game_boy_player_joybus_requests_with_the_wrong_console_kind() {
    let session_id = SessionId(106);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

    let request = expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]);
    let forged_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameCube),
        GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0000, 0x0008, 0x1122_3344),
    );

    let request_error = session
        .execute_pending_game_boy_player_joybus_command(forged_request, request.pending_command().command())
        .unwrap_err();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        request_error.message(),
        "gba linked session expected pending JoyBus host command for session 106 GameBoyAdvance console 0, but received session 106 GameCube console 0"
    );
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
    assert_eq!(
        expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]),
        request
    );
}

#[test]
fn session_rejects_invalid_pending_game_boy_player_joybus_command_packets_without_consuming_pending_host_work() {
    let session_id = SessionId(42);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

    let request = expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]);
    let packet_error = session
        .execute_pending_game_boy_player_joybus_command_packet(request, &[0x15, 0x44])
        .unwrap_err();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        packet_error.message(),
        "game boy player receive packets must contain 5 bytes, but 2 were provided"
    );
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
    assert_eq!(session.pending_joybus_host_command_requests().unwrap().len(), 1);
}
