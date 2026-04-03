use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_gba_loader::GbaProgramLoadRequest;
use emulation_session_types::SessionId;

use super::super::{
    HeadlessGbaLinkedSessionAppliedInputUpdate, HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_with_driver_and_input_script,
    run_gba_linked_session_with_driver_and_owner_configuration, run_gba_linked_session_with_driver_and_scripts,
};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_test_media::build_test_cartridge_rom;

use super::test_support::{
    HeadlessGbaLinkedSessionJoybusHostTransferScriptTestExt, HeadlessGbaLinkedSessionJoybusModeScriptTestExt,
    HeadlessGbaLinkedSessionJoybusPacketScriptTestExt, expect_game_boy_player_blocked_request, expect_game_boy_player_serviced_command,
    game_boy_player_applied_joybus_host_transfer_update, game_boy_player_applied_joybus_mode_update, game_boy_player_applied_joybus_packet_update,
};

#[test]
fn run_gba_linked_session_with_driver_and_input_script_applies_updates_once_per_successful_step() {
    let session_id = SessionId(97);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
    let input_script = HeadlessGbaLinkedSessionInputScript::default()
        .with_pressed_keys_step(0, 0, 0x0001)
        .unwrap()
        .with_pressed_keys_step(0, 1, 0x0000)
        .unwrap();

    driver.write_key_control_for_test(0, 0x4000 | 0x0001).unwrap();

    let run_outcome = run_gba_linked_session_with_driver_and_input_script(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(2)
            .with_elapsed_cycles_per_step(0),
        driver,
        input_script,
    )
    .unwrap();

    assert_eq!(run_outcome.applied_input_update_count(), 2);
    assert_eq!(
        run_outcome.applied_input_updates(),
        &[
            HeadlessGbaLinkedSessionAppliedInputUpdate::new(0, 0, 0x0001, true),
            HeadlessGbaLinkedSessionAppliedInputUpdate::new(1, 0, 0x0000, false),
        ]
    );
    assert_eq!(run_outcome.session_step_count(), 2);
}

#[test]
fn run_gba_linked_session_with_driver_and_input_script_does_not_reapply_step_updates_after_blocked_joybus_work() {
    let session_id = SessionId(98);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
    let input_script = HeadlessGbaLinkedSessionInputScript::default()
        .with_pressed_keys_step(0, 0, 0x0001)
        .unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0000, 0x0000, 0x1122_3344)
        .unwrap();

    let run_outcome = run_gba_linked_session_with_driver_and_input_script(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(1)
            .with_elapsed_cycles_per_step(0),
        driver,
        input_script,
    )
    .unwrap();

    assert_eq!(run_outcome.applied_input_update_count(), 1);
    assert_eq!(
        run_outcome.applied_input_updates(),
        &[HeadlessGbaLinkedSessionAppliedInputUpdate::new(
            0, 0, 0x0001, false
        )]
    );
    assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_request_count(), 1);
    assert_eq!(
        expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(
        run_outcome.blocked_joybus_host_work_reports()[0]
            .serviced_joybus_commands()
            .len(),
        1
    );
    assert_eq!(run_outcome.session_step_count(), 1);
}

#[test]
fn run_gba_linked_session_with_driver_and_scripts_applies_joybus_packets_once_per_successful_step() {
    let session_id = SessionId(99);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
    let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
        .with_joybus_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 })
        .unwrap()
        .with_joybus_packet_step(0, 1, GbaGameBoyPlayerJoybusCommand::Poll)
        .unwrap();

    driver
        .prime_game_boy_player_joybus_mode(0, 0x0040, 0x0000)
        .unwrap();

    let run_outcome = run_gba_linked_session_with_driver_and_scripts(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(2)
            .with_elapsed_cycles_per_step(0),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        joybus_packet_script,
    )
    .unwrap();

    assert_eq!(run_outcome.applied_input_update_count(), 0);
    assert_eq!(run_outcome.applied_joybus_packet_update_count(), 2);
    assert_eq!(
        run_outcome.applied_joybus_packet_updates(),
        &[
            game_boy_player_applied_joybus_packet_update(
                0,
                0,
                GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 },
                GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status: 0x02 },
            ),
            game_boy_player_applied_joybus_packet_update(
                1,
                0,
                GbaGameBoyPlayerJoybusCommand::Poll,
                GbaGameBoyPlayerJoybusResponse::Status { status: 0x02 },
            ),
        ]
    );
    assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
    assert_eq!(run_outcome.session_step_count(), 2);
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_applies_joybus_mode_steps_before_packets_for_loaded_consoles() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-joybus-mode-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(109);
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
            let driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(
                session_id,
                &[GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)],
            )
            .unwrap();
            let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
                .with_joybus_mode_step(0, 0, 0x0040, 0x0030)
                .unwrap();
            let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
                .with_joybus_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Poll)
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0),
                driver,
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                joybus_mode_script,
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                joybus_packet_script,
            )
            .unwrap();

            assert_eq!(run_outcome.initial_machine_load_report_count(), 1);
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(0).unwrap().boot_path()), "SkipBios");
            assert_eq!(run_outcome.applied_input_update_count(), 0);
            assert_eq!(run_outcome.applied_joybus_packet_update_count(), 1);
            assert_eq!(
                run_outcome.applied_joybus_packet_updates(),
                &[game_boy_player_applied_joybus_packet_update(
                    0,
                    0,
                    GbaGameBoyPlayerJoybusCommand::Poll,
                    GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                )]
            );
            assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
            assert_eq!(run_outcome.session_step_count(), 1);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_applies_joybus_mode_steps_after_earlier_blocked_host_work() {
    let session_id = SessionId(110);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
    let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
        .with_joybus_mode_step(0, 1, 0x0040, 0x0030)
        .unwrap();
    let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
        .with_joybus_packet_step(0, 1, GbaGameBoyPlayerJoybusCommand::Poll)
        .unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0000, 0x0000, 0x1122_3344)
        .unwrap();

    let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(2)
            .with_elapsed_cycles_per_step(0),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        joybus_mode_script,
        HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
        joybus_packet_script,
    )
    .unwrap();

    assert_eq!(run_outcome.applied_input_update_count(), 0);
    assert_eq!(run_outcome.applied_joybus_mode_update_count(), 1);
    assert_eq!(
        run_outcome.applied_joybus_mode_updates(),
        &[game_boy_player_applied_joybus_mode_update(1, 0, 0x0040, 0x0030)]
    );
    assert_eq!(run_outcome.applied_joybus_host_transfer_update_count(), 0);
    assert_eq!(run_outcome.applied_joybus_packet_update_count(), 1);
    assert_eq!(
        run_outcome.applied_joybus_packet_updates(),
        &[game_boy_player_applied_joybus_packet_update(
            1,
            0,
            GbaGameBoyPlayerJoybusCommand::Poll,
            GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
        )]
    );
    assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
    assert_eq!(
        expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(run_outcome.session_step_count(), 2);
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_applies_joybus_host_transfer_steps_after_earlier_blocked_host_work() {
    let session_id = SessionId(111);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
    let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
        .with_joybus_host_transfer_step(0, 1, 0x0040, 0x0030, 0x5566_7788)
        .unwrap();
    let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
        .with_joybus_packet_step(0, 1, GbaGameBoyPlayerJoybusCommand::Poll)
        .unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0000, 0x0000, 0x1122_3344)
        .unwrap();

    let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(2)
            .with_elapsed_cycles_per_step(0),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        HeadlessGbaLinkedSessionJoybusModeScript::default(),
        joybus_host_transfer_script,
        joybus_packet_script,
    )
    .unwrap();

    assert_eq!(run_outcome.applied_input_update_count(), 0);
    assert_eq!(run_outcome.applied_joybus_mode_update_count(), 0);
    assert_eq!(
        run_outcome.applied_joybus_host_transfer_updates(),
        &[game_boy_player_applied_joybus_host_transfer_update(
            1,
            0,
            0x0040,
            0x0030,
            0x5566_7788
        )]
    );
    assert_eq!(run_outcome.applied_joybus_packet_update_count(), 1);
    assert_eq!(
        run_outcome.applied_joybus_packet_updates(),
        &[game_boy_player_applied_joybus_packet_update(
            1,
            0,
            GbaGameBoyPlayerJoybusCommand::Poll,
            GbaGameBoyPlayerJoybusResponse::Status { status: 0x38 },
        )]
    );
    assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 2);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports()[1].session_step_index(), 1);
    assert_eq!(
        expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[1].pending_joybus_host_command_requests()[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(
        expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[1].pending_joybus_host_command_requests()[0])
            .pending_command()
            .joybus_status(),
        0x0038
    );
    assert_eq!(
        expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[1].pending_joybus_host_command_requests()[0])
            .pending_command()
            .joybus_transmit_data(),
        0x5566_7788
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(run_outcome.blocked_joybus_host_work_reports()[1].serviced_joybus_commands()[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x5566_7788,
            status: 0x38,
        }
    );
    assert_eq!(run_outcome.session_step_count(), 2);
}

#[test]
fn run_gba_linked_session_with_driver_and_scripts_does_not_reapply_joybus_packets_after_blocked_host_work() {
    let session_id = SessionId(100);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
    let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
        .with_joybus_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Poll)
        .unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0000, 0x0000, 0x1122_3344)
        .unwrap();

    let run_outcome = run_gba_linked_session_with_driver_and_scripts(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(1)
            .with_elapsed_cycles_per_step(0),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        joybus_packet_script,
    )
    .unwrap();

    assert_eq!(run_outcome.applied_input_update_count(), 0);
    assert_eq!(run_outcome.applied_joybus_packet_update_count(), 1);
    assert_eq!(
        run_outcome.applied_joybus_packet_updates(),
        &[game_boy_player_applied_joybus_packet_update(
            0,
            0,
            GbaGameBoyPlayerJoybusCommand::Poll,
            GbaGameBoyPlayerJoybusResponse::Status { status: 0x08 },
        )]
    );
    assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_request_count(), 1);
    assert_eq!(
        expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(
        run_outcome.blocked_joybus_host_work_reports()[0]
            .serviced_joybus_commands()
            .len(),
        1
    );
    assert_eq!(run_outcome.session_step_count(), 1);
}

#[test]
fn run_gba_linked_session_with_driver_and_scripts_allows_non_transfer_joybus_packets_while_transfer_host_work_remains_blocked() {
    for command in [
        GbaGameBoyPlayerJoybusCommand::Reset,
        GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x5566_7788 },
    ] {
        let session_id = SessionId(112);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
        let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_joybus_packet_step(0, 0, command)
            .unwrap();

        driver
            .prime_game_boy_player_joybus_host_transfer_request(0, 0x0000, 0x0000, 0x1122_3344)
            .unwrap();

        let run_outcome = run_gba_linked_session_with_driver_and_scripts(
            HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_target_session_step_count(1)
                .with_elapsed_cycles_per_step(0),
            driver,
            HeadlessGbaLinkedSessionInputScript::default(),
            joybus_packet_script,
        )
        .unwrap();

        let (expected_packet_response, expected_pending_status, expected_serviced_response) = match command {
            GbaGameBoyPlayerJoybusCommand::Reset => (
                GbaGameBoyPlayerJoybusResponse::Status { status: 0x08 },
                0x0008,
                GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: 0x1122_3344,
                    status: 0x08,
                },
            ),
            GbaGameBoyPlayerJoybusCommand::Receive { .. } => (
                GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status: 0x0A },
                0x000A,
                GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: 0x1122_3344,
                    status: 0x0A,
                },
            ),
            GbaGameBoyPlayerJoybusCommand::Poll | GbaGameBoyPlayerJoybusCommand::Transfer => {
                panic!("expected a non-transfer direct JoyBus command")
            }
        };

        assert_eq!(run_outcome.applied_input_update_count(), 0);
        assert_eq!(run_outcome.applied_joybus_packet_update_count(), 1);
        assert_eq!(
            run_outcome.applied_joybus_packet_updates(),
            &[game_boy_player_applied_joybus_packet_update(
                0,
                0,
                command,
                expected_packet_response
            )]
        );
        assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
        assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
        assert_eq!(
            expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
                .pending_command()
                .command(),
            GbaGameBoyPlayerJoybusCommand::Transfer
        );
        assert_eq!(
            expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
                .pending_command()
                .joybus_status(),
            expected_pending_status
        );
        assert_eq!(
            expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
                .pending_command()
                .joybus_transmit_data(),
            0x1122_3344
        );
        assert_eq!(
            expect_game_boy_player_serviced_command(run_outcome.blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0]).response(),
            expected_serviced_response
        );
        assert_eq!(run_outcome.session_step_count(), 1);
    }
}
