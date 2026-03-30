use super::gba_linked_session_test_support::*;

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
