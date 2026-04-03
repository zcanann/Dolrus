use super::gba_linked_session_test_support::*;

#[test]
fn session_can_execute_direct_joybus_command_packets_against_a_target_console() {
    let session_id = SessionId(99);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .set_game_boy_player_joybus_mode(1, 0x0040, 0x0000)
        .unwrap();

    let (encoded_command, command_len) = GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 }.encode();
    let (encoded_response, response_len) = session
        .execute_joybus_command_packet(1, &encoded_command[..command_len])
        .unwrap();
    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let step_outcome = session.step(0).unwrap();

    assert_eq!(&encoded_response[..response_len], &[0x02]);
    assert_eq!(machine_0_state.mode(), GbaSerialMode::Gpio);
    assert_eq!(machine_1_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(machine_1_state.joybus_control(), 0x0042);
    assert_eq!(machine_1_state.joybus_status(), 0x0002);
    assert_eq!(machine_1_state.joybus_receive_data(), 0x1122_3344);
    assert!(!step_outcome.blocked_on_joybus_host_work());
    assert!(step_outcome.pending_joybus_host_command_requests().is_empty());
    assert_eq!(step_outcome.machine_step_outcomes().len(), 2);
}

#[test]
fn session_rejects_direct_joybus_command_packets_while_target_console_has_pending_host_work() {
    let session_id = SessionId(109);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 1, 0x1122_3344);

    let (encoded_command, command_len) = GbaGameBoyPlayerJoybusCommand::Transfer.encode();
    let packet_error = session
        .execute_joybus_command_packet(1, &encoded_command[..command_len])
        .unwrap_err();
    let joybus_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let step_outcome = session.step(0).unwrap();

    assert_eq!(
        packet_error.message(),
        "gba linked session cannot execute a direct Game Boy Player JoyBus command for console 1 while pending JoyBus host command Transfer remains blocked; use the pending JoyBus host command API instead"
    );
    assert!(step_outcome.blocked_on_joybus_host_work());
    assert_eq!(step_outcome.pending_joybus_host_command_requests().len(), 1);
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
    assert_eq!(joybus_state.joybus_transmit_data(), 0x1122_3344);
}

#[test]
fn session_allows_non_transfer_direct_joybus_command_packets_while_transfer_host_work_remains_blocked() {
    let session_id = SessionId(112);

    for command in [
        GbaGameBoyPlayerJoybusCommand::Reset,
        GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x5566_7788 },
    ] {
        let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

        configure_pending_game_boy_player_joybus_transfer(&mut session, 1, 0x1122_3344);

        let (encoded_command, command_len) = command.encode();
        let (encoded_response, response_len) = session
            .execute_joybus_command_packet(1, &encoded_command[..command_len])
            .unwrap();
        let joybus_state = session.machine(1).unwrap().serial_port_state().unwrap();
        let step_outcome = session.step(0).unwrap();

        let (expected_response, expected_joybus_control, expected_joybus_status, expected_joybus_receive_data) = match command {
            GbaGameBoyPlayerJoybusCommand::Reset => (GbaGameBoyPlayerJoybusResponse::Status { status: 0x08 }, 0x0001, 0x0008, 0),
            GbaGameBoyPlayerJoybusCommand::Receive { received_data } => {
                (GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status: 0x0A }, 0x0002, 0x000A, received_data)
            }
            GbaGameBoyPlayerJoybusCommand::Poll | GbaGameBoyPlayerJoybusCommand::Transfer => {
                panic!("expected a non-transfer direct JoyBus command")
            }
        };

        assert_eq!(
            GbaGameBoyPlayerJoybusResponse::decode(command, &encoded_response[..response_len]).unwrap(),
            expected_response
        );
        assert!(step_outcome.blocked_on_joybus_host_work());
        assert_eq!(step_outcome.pending_joybus_host_command_requests().len(), 1);
        assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
        assert_eq!(joybus_state.joybus_control(), expected_joybus_control);
        assert_eq!(joybus_state.joybus_status(), expected_joybus_status);
        assert_eq!(joybus_state.joybus_receive_data(), expected_joybus_receive_data);
        assert_eq!(joybus_state.joybus_transmit_data(), 0x1122_3344);
        assert!(joybus_state.joybus_activity_pending());
    }
}

#[test]
fn session_rejects_game_boy_player_joybus_mode_updates_while_target_console_has_pending_host_work() {
    let session_id = SessionId(110);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 1, 0x1122_3344);

    let mode_error = session
        .set_game_boy_player_joybus_mode(1, 0x0040, 0x0030)
        .unwrap_err();
    let joybus_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let step_outcome = session.step(0).unwrap();

    assert_eq!(
        mode_error.message(),
        "gba linked session cannot rewrite Game Boy Player JoyBus mode for console 1 while pending JoyBus host command Transfer remains blocked"
    );
    assert!(step_outcome.blocked_on_joybus_host_work());
    assert_eq!(step_outcome.pending_joybus_host_command_requests().len(), 1);
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert_eq!(joybus_state.joybus_control(), 0x0000);
    assert_eq!(joybus_state.joybus_status(), 0x0008);
    assert_eq!(joybus_state.joybus_transmit_data(), 0x1122_3344);
}

#[test]
fn session_rejects_game_boy_player_joybus_host_transfer_replacements_while_target_console_has_pending_host_work() {
    let session_id = SessionId(111);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .set_game_boy_player_joybus_host_transfer_request(1, 0x0040, 0x0030, 0x1122_3344)
        .unwrap();

    let transfer_error = session
        .set_game_boy_player_joybus_host_transfer_request(1, 0x0040, 0x0030, 0x5566_7788)
        .unwrap_err();
    let joybus_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let step_outcome = session.step(0).unwrap();

    assert_eq!(
        transfer_error.message(),
        "gba linked session cannot replace Game Boy Player JoyBus host work for console 1 while pending JoyBus host command Transfer remains blocked"
    );
    assert!(step_outcome.blocked_on_joybus_host_work());
    assert_eq!(step_outcome.pending_joybus_host_command_requests().len(), 1);
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert_eq!(joybus_state.joybus_control(), 0x0040);
    assert_eq!(joybus_state.joybus_status(), 0x0038);
    assert_eq!(joybus_state.joybus_transmit_data(), 0x1122_3344);
}

#[test]
fn step_allows_handled_joybus_commands_once_no_host_command_is_pending() {
    let session_id = SessionId(38);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .set_game_boy_player_joybus_mode(0, 0x0040, 0x0000)
        .unwrap();
    session
        .execute_game_boy_player_joybus_command(0, GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 })
        .unwrap();

    let step_outcome = session.step(0).unwrap();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 2);
    assert_eq!(joybus_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(joybus_state.joybus_control(), 0x0042);
    assert_eq!(joybus_state.joybus_status(), 0x0002);
    assert_eq!(joybus_state.joybus_receive_data(), 0x1122_3344);
    assert_eq!(joybus_state.pending_joybus_host_command(), None);
    assert!(!joybus_state.joybus_activity_pending());
    assert_eq!(joybus_state.unsupported_activity(), None);
}
