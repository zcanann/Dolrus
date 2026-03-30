use super::gba_linked_session_test_support::*;

#[test]
fn session_can_service_blocked_joybus_host_work_batches_without_losing_the_blocked_step_snapshot() {
    let session_id = SessionId(123);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .set_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0000, 0x1122_3344)
        .unwrap();

    let blocked_step_outcome = session.step(0).unwrap();
    let blocked_request = expect_game_boy_player_request(blocked_step_outcome.pending_joybus_host_command_requests()[0]);

    session.write_game_boy_player_joybus_status(0, 0x0030).unwrap();

    let refreshed_request = expect_game_boy_player_request(session.pending_joybus_host_command_requests().unwrap()[0]);
    let blocked_batch = session
        .service_blocked_joybus_host_command_batch(blocked_step_outcome.pending_joybus_host_command_requests())
        .unwrap();
    let follow_up_step_outcome = session.step(0).unwrap();

    assert!(blocked_step_outcome.blocked_on_joybus_host_work());
    assert_eq!(
        blocked_batch.pending_joybus_host_command_requests(),
        blocked_step_outcome.pending_joybus_host_command_requests()
    );
    assert_eq!(blocked_batch.pending_joybus_host_command_requests().len(), 1);
    assert_eq!(blocked_batch.serviced_joybus_commands().len(), 1);
    assert_ne!(
        expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).request(),
        blocked_request
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).request(),
        refreshed_request
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
    );
    assert!(!follow_up_step_outcome.blocked_on_joybus_host_work());
    assert!(
        follow_up_step_outcome
            .pending_joybus_host_command_requests()
            .is_empty()
    );
}

#[test]
fn session_can_step_and_service_blocked_joybus_host_work_without_reconstructing_the_blocked_snapshot() {
    let session_id = SessionId(124);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .set_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0000, 0x1122_3344)
        .unwrap();

    let stepped_outcome = session
        .step_and_service_blocked_joybus_host_command_batch(0)
        .unwrap();
    let (step_outcome, blocked_batch) = stepped_outcome.into_parts();
    let follow_up_step_outcome = session.step(0).unwrap();

    assert!(step_outcome.blocked_on_joybus_host_work());
    assert_eq!(step_outcome.pending_joybus_host_command_requests().len(), 1);
    assert_eq!(
        step_outcome.pending_joybus_host_command_requests()[0].console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );

    let blocked_batch = blocked_batch.expect("expected blocked JoyBus host-work batch");
    assert_eq!(
        blocked_batch.pending_joybus_host_command_requests(),
        step_outcome.pending_joybus_host_command_requests()
    );
    assert_eq!(blocked_batch.serviced_joybus_commands().len(), 1);
    assert_eq!(
        expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x08,
        }
    );
    assert!(!follow_up_step_outcome.blocked_on_joybus_host_work());
    assert!(
        follow_up_step_outcome
            .pending_joybus_host_command_requests()
            .is_empty()
    );
}

#[test]
fn session_service_pending_joybus_host_command_batch_rejects_short_batches_after_pending_work_disappears() {
    let session_id = SessionId(136);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);
    configure_pending_game_boy_player_joybus_transfer(&mut session, 2, 0x5566_7788);

    let first_request = session.pending_joybus_host_command_requests().unwrap()[0];
    session
        .execute_pending_joybus_host_command(first_request)
        .unwrap();

    let batch_error = session
        .service_pending_joybus_host_command_batch(2)
        .unwrap_err();

    assert_eq!(
        batch_error.message(),
        "gba linked session expected to service 2 pending JoyBus host command request(s), but only 1 remained"
    );
    assert_eq!(session.pending_joybus_host_command_requests().unwrap().len(), 1);
    assert_eq!(
        session.pending_joybus_host_command_requests().unwrap()[0].console_handle(),
        ConsoleHandle::new(session_id, 2, ConsoleKind::GameBoyAdvance)
    );
}

#[test]
fn session_service_blocked_joybus_host_work_batches_rejects_console_order_drift_from_the_blocked_snapshot() {
    let session_id = SessionId(137);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);
    configure_pending_game_boy_player_joybus_transfer(&mut session, 2, 0x5566_7788);

    let blocked_requests = session.pending_joybus_host_command_requests().unwrap();
    session
        .execute_pending_joybus_host_command(blocked_requests[0])
        .unwrap();
    configure_pending_game_boy_player_joybus_transfer(&mut session, 1, 0x99AA_BBCC);

    let batch_error = session
        .service_blocked_joybus_host_command_batch(&blocked_requests)
        .unwrap_err();

    assert_eq!(
        batch_error.message(),
        "gba linked session expected blocked JoyBus host command batch entry 0 for session 137 GameBoyAdvance console 0, but the next pending request is session 137 GameBoyAdvance console 1"
    );
    let pending_requests = session.pending_joybus_host_command_requests().unwrap();
    assert_eq!(pending_requests.len(), 2);
    assert_eq!(
        pending_requests[0].console_handle(),
        ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        pending_requests[1].console_handle(),
        ConsoleHandle::new(session_id, 2, ConsoleKind::GameBoyAdvance)
    );
}

#[test]
fn session_service_blocked_joybus_host_work_batches_rejects_partial_blocked_snapshot_prefixes() {
    let session_id = SessionId(139);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);
    configure_pending_game_boy_player_joybus_transfer(&mut session, 2, 0x5566_7788);

    let blocked_requests = session.pending_joybus_host_command_requests().unwrap();
    let batch_error = session
        .service_blocked_joybus_host_command_batch(&blocked_requests[..1])
        .unwrap_err();

    assert_eq!(
        batch_error.message(),
        "gba linked session expected blocked JoyBus host command batch to contain 2 pending request(s), but the blocked snapshot contained 1"
    );
    let pending_requests = session.pending_joybus_host_command_requests().unwrap();
    assert_eq!(pending_requests.len(), 2);
    assert_eq!(
        pending_requests[0].console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        pending_requests[1].console_handle(),
        ConsoleHandle::new(session_id, 2, ConsoleKind::GameBoyAdvance)
    );
}

#[test]
fn session_service_blocked_joybus_host_work_batches_do_not_partially_service_earlier_requests_when_additional_pending_work_is_inserted() {
    let session_id = SessionId(138);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);
    configure_pending_game_boy_player_joybus_transfer(&mut session, 2, 0x5566_7788);

    let blocked_requests = session.pending_joybus_host_command_requests().unwrap();
    configure_pending_game_boy_player_joybus_transfer(&mut session, 1, 0x99AA_BBCC);

    let batch_error = session
        .service_blocked_joybus_host_command_batch(&blocked_requests)
        .unwrap_err();

    assert_eq!(
        batch_error.message(),
        "gba linked session expected blocked JoyBus host command batch to contain 3 pending request(s), but the blocked snapshot contained 2"
    );
    let pending_requests = session.pending_joybus_host_command_requests().unwrap();
    assert_eq!(pending_requests.len(), 3);
    assert_eq!(
        pending_requests[0].console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        pending_requests[1].console_handle(),
        ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        pending_requests[2].console_handle(),
        ConsoleHandle::new(session_id, 2, ConsoleKind::GameBoyAdvance)
    );
}
