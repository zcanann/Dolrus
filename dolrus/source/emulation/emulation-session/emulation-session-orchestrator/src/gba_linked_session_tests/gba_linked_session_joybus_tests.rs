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
fn session_step_advances_loaded_arm7tdmi_programs_during_normal_machine_stepping() {
    std::thread::Builder::new()
        .name("emulation-session-arm7-machine-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(100);
            let multiboot_payload_bytes = build_test_joybus_bootstrap_multiboot_payload();
            let mut session = GbaLinkedSession::from_optional_program_load_requests(
                session_id,
                &[
                    None,
                    Some(GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)),
                ],
            )
            .unwrap();

            let mut executed_instruction_count = 0u32;
            for _step_index in 0..128 {
                let step_outcome = session.step(1).unwrap();
                assert_eq!(step_outcome.machine_step_outcomes().len(), 2);
                assert_eq!(
                    step_outcome
                        .machine_step_outcome(0)
                        .unwrap()
                        .executed_arm7tdmi_instruction_count(),
                    0
                );
                executed_instruction_count += step_outcome
                    .machine_step_outcome(1)
                    .unwrap()
                    .executed_arm7tdmi_instruction_count();
                let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
                if machine_1_state.mode() == GbaSerialMode::JoyBus && machine_1_state.joybus_control() == 0x0040 && machine_1_state.joybus_status() == 0x0030 {
                    break;
                }
            }
            let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
            let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();

            assert!(executed_instruction_count > 0);
            assert_eq!(machine_0_state.mode(), GbaSerialMode::Gpio);
            assert_eq!(machine_1_state.mode(), GbaSerialMode::JoyBus);
            assert_eq!(machine_1_state.joybus_control(), 0x0040);
            assert_eq!(machine_1_state.joybus_status(), 0x0030);
            assert!(
                session
                    .pending_joybus_host_command_requests()
                    .unwrap()
                    .is_empty()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_surfaces_pending_joybus_host_commands_without_advancing_machine_state() {
    let session_id = SessionId(35);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

    let pending_requests = session.pending_joybus_host_command_requests().unwrap();
    let step_outcome = session.step(0).unwrap();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(pending_requests.len(), 1);
    assert_eq!(
        pending_requests[0].console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(pending_requests[0].console_index(), 0);
    assert_eq!(
        expect_game_boy_player_request(pending_requests[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert!(step_outcome.blocked_on_joybus_host_work());
    assert_eq!(step_outcome.machine_step_outcomes().len(), 0);
    assert_eq!(step_outcome.pending_joybus_host_command_requests(), pending_requests.as_slice());
    assert!(step_outcome.completed_frame_events().is_empty());
    assert!(step_outcome.completed_frame_publications().is_empty());
    assert_eq!(joybus_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(joybus_state.joybus_transmit_data(), 0x1122_3344);
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
    assert_eq!(joybus_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::JoyBus));
}

#[test]
fn step_surfaces_pending_joybus_host_commands_for_every_pending_console_without_advancing_machine_state() {
    let session_id = SessionId(104);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);
    configure_pending_game_boy_player_joybus_transfer(&mut session, 2, 0x5566_7788);

    let pending_requests = session.pending_joybus_host_command_requests().unwrap();
    let step_outcome = session.step(0).unwrap();
    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

    assert_eq!(pending_requests.len(), 2);
    assert_eq!(
        pending_requests[0].console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(pending_requests[0].console_index(), 0);
    assert_eq!(
        expect_game_boy_player_request(pending_requests[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(
        pending_requests[1].console_handle(),
        ConsoleHandle::new(session_id, 2, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(pending_requests[1].console_index(), 2);
    assert_eq!(
        expect_game_boy_player_request(pending_requests[1])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert!(step_outcome.blocked_on_joybus_host_work());
    assert_eq!(step_outcome.machine_step_outcomes().len(), 0);
    assert_eq!(step_outcome.pending_joybus_host_command_requests(), pending_requests.as_slice());
    assert!(step_outcome.completed_frame_events().is_empty());
    assert!(step_outcome.completed_frame_publications().is_empty());
    assert_eq!(machine_0_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(machine_0_state.joybus_transmit_data(), 0x1122_3344);
    assert_eq!(machine_1_state.mode(), GbaSerialMode::Gpio);
    assert_eq!(machine_2_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(machine_2_state.joybus_transmit_data(), 0x5566_7788);
    assert_eq!(machine_0_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert_eq!(machine_2_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(machine_0_state.joybus_activity_pending());
    assert!(machine_2_state.joybus_activity_pending());
}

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
    assert_eq!(session.pending_joybus_host_command_requests().unwrap(), Vec::new());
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
