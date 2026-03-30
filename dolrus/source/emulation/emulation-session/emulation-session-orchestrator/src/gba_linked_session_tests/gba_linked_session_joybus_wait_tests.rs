use super::gba_linked_session_test_support::*;

#[test]
fn session_can_wait_for_pending_joybus_host_work_that_is_already_blocking() {
    let session_id = SessionId(117);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 1, 0x1122_3344);

    let pending_requests = session.pending_joybus_host_command_requests().unwrap();
    let wait_outcome = session
        .wait_until_pending_joybus_host_command_requests()
        .unwrap();
    let blocked_batch = wait_outcome.blocked_joybus_host_work_batch();
    let waited_requests = blocked_batch.pending_joybus_host_command_requests();
    let joybus_state = session.machine(1).unwrap().serial_port_state().unwrap();

    assert_eq!(waited_requests, pending_requests.as_slice());
    assert_eq!(waited_requests.len(), 1);
    assert!(blocked_batch.serviced_joybus_commands().is_empty());
    assert_eq!(
        expect_game_boy_player_request(waited_requests[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(joybus_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(joybus_state.joybus_transmit_data(), 0x1122_3344);
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
}

#[test]
fn session_can_wait_until_a_loaded_program_surfaces_pending_joybus_host_work() {
    std::thread::Builder::new()
        .name("emulation-session-joybus-host-wait-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(118);
            let multiboot_payload_bytes = build_test_pending_joybus_host_transfer_multiboot_payload(0x1122_3344);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)],
            )
            .unwrap();

            let wait_outcome = session
                .wait_until_pending_joybus_host_command_requests()
                .unwrap();
            let blocked_batch = wait_outcome.blocked_joybus_host_work_batch();
            let waited_requests = blocked_batch.pending_joybus_host_command_requests();
            let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

            assert_eq!(waited_requests.len(), 1);
            assert!(blocked_batch.serviced_joybus_commands().is_empty());
            assert_eq!(
                expect_game_boy_player_request(waited_requests[0])
                    .pending_command()
                    .command(),
                GbaGameBoyPlayerJoybusCommand::Transfer
            );
            assert_eq!(
                expect_game_boy_player_request(waited_requests[0])
                    .pending_command()
                    .joybus_transmit_data(),
                0x1122_3344
            );
            assert_eq!(joybus_state.mode(), GbaSerialMode::JoyBus);
            assert_eq!(joybus_state.joybus_control(), 0x0040);
            assert_eq!(joybus_state.joybus_status(), 0x0038);
            assert_eq!(joybus_state.joybus_transmit_data(), 0x1122_3344);
            assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
            assert!(joybus_state.joybus_activity_pending());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn session_wait_for_pending_joybus_host_work_rejects_zero_progress_sessions() {
    let mut session = GbaLinkedSession::new(SessionId(119), 1).unwrap();

    let wait_error = session
        .wait_until_pending_joybus_host_command_requests_with_zero_progress_limit(3)
        .unwrap_err();

    assert_eq!(
        wait_error.message(),
        "gba linked session could not reach pending JoyBus host work because session stepping made no observable progress for 3 one-cycle steps"
    );
}

#[test]
fn session_wait_for_pending_joybus_host_work_preserves_completed_frame_publications() {
    std::thread::Builder::new()
        .name("emulation-session-joybus-host-wait-frame-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(120);
            let multiboot_payload_bytes = build_test_pending_joybus_host_transfer_multiboot_payload(0x1122_3344);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

            session.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160 - 1).unwrap();
            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes))
                .unwrap();

            let wait_outcome = session
                .wait_until_pending_joybus_host_command_requests()
                .unwrap();
            let blocked_batch = wait_outcome.blocked_joybus_host_work_batch();

            assert_eq!(blocked_batch.pending_joybus_host_command_requests().len(), 1);
            assert_eq!(wait_outcome.completed_frame_publications().len(), 1);
            assert!(blocked_batch.serviced_joybus_commands().is_empty());
            assert_eq!(
                wait_outcome.completed_frame_publications()[0].console_handle(),
                ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
            );
            assert_eq!(
                wait_outcome.completed_frame_publications()[0]
                    .completed_frame()
                    .frame_index(),
                FrameIndex(0)
            );
            assert_eq!(
                expect_game_boy_player_request(blocked_batch.pending_joybus_host_command_requests()[0])
                    .pending_command()
                    .joybus_transmit_data(),
                0x1122_3344
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn session_can_wait_for_and_service_pending_joybus_host_work_batches_in_console_order() {
    let session_id = SessionId(121);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);
    configure_pending_game_boy_player_joybus_transfer(&mut session, 2, 0x5566_7788);

    let waited_batch = session
        .wait_for_and_service_pending_joybus_host_command_batch()
        .unwrap();
    let blocked_batch = waited_batch.blocked_joybus_host_work_batch();
    let step_outcome = session.step(0).unwrap();
    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

    assert!(waited_batch.completed_frame_publications().is_empty());
    assert_eq!(blocked_batch.pending_joybus_host_command_requests().len(), 2);
    assert_eq!(
        blocked_batch.pending_joybus_host_command_requests()[0].console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        blocked_batch.pending_joybus_host_command_requests()[1].console_handle(),
        ConsoleHandle::new(session_id, 2, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(blocked_batch.serviced_joybus_commands().len(), 2);
    assert_eq!(
        expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x08,
        }
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[1]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x5566_7788,
            status: 0x08,
        }
    );
    assert!(!step_outcome.blocked_on_joybus_host_work());
    assert!(step_outcome.pending_joybus_host_command_requests().is_empty());
    assert_eq!(machine_0_state.pending_joybus_host_command(), None);
    assert_eq!(machine_2_state.pending_joybus_host_command(), None);
}

#[test]
fn session_wait_and_service_pending_joybus_host_work_preserves_completed_frame_publications() {
    std::thread::Builder::new()
        .name("emulation-session-joybus-host-wait-and-service-frame-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(122);
            let multiboot_payload_bytes = build_test_pending_joybus_host_transfer_multiboot_payload(0x1122_3344);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

            session.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160 - 1).unwrap();
            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes))
                .unwrap();

            let waited_batch = session
                .wait_for_and_service_pending_joybus_host_command_batch()
                .unwrap();
            let blocked_batch = waited_batch.blocked_joybus_host_work_batch();
            let step_outcome = session.step(0).unwrap();

            assert_eq!(waited_batch.completed_frame_publications().len(), 1);
            assert_eq!(
                waited_batch.completed_frame_publications()[0].console_handle(),
                ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
            );
            assert_eq!(
                waited_batch.completed_frame_publications()[0]
                    .completed_frame()
                    .frame_index(),
                FrameIndex(0)
            );
            assert_eq!(blocked_batch.pending_joybus_host_command_requests().len(), 1);
            assert_eq!(blocked_batch.serviced_joybus_commands().len(), 1);
            assert_eq!(
                expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).response(),
                GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: 0x1122_3344,
                    status: 0x38,
                }
            );
            assert!(!step_outcome.blocked_on_joybus_host_work());
            assert!(step_outcome.pending_joybus_host_command_requests().is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
}
