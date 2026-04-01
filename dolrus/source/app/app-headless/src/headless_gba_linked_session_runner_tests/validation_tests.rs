use emulation_gba_link::GbaGameBoyPlayerJoybusCommand;
use emulation_gba_loader::GbaProgramLoadRequest;
use emulation_session_types::SessionId;

use super::super::{
    HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_with_driver, run_gba_linked_session_with_driver_and_input_script,
    run_gba_linked_session_with_driver_and_owner_configuration, run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates,
    run_gba_linked_session_with_driver_and_scripts,
};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_update_script::{
    HeadlessGbaLinkedSessionProgramClearStep, HeadlessGbaLinkedSessionProgramLoadStep, HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep,
    HeadlessGbaLinkedSessionProgramUpdateScript,
};
use crate::headless_gba_test_media::{build_active_normal_8_transfer_multiboot_payload, build_e_reader_test_cartridge_rom, build_test_cartridge_rom};

use super::test_support::{
    HeadlessGbaLinkedSessionJoybusHostTransferScriptTestExt, HeadlessGbaLinkedSessionJoybusModeScriptTestExt,
    HeadlessGbaLinkedSessionJoybusPacketScriptTestExt, game_boy_player_bootstrap_target,
};

#[test]
fn run_gba_linked_session_with_driver_rejects_configuration_mismatches() {
    let driver = HeadlessGbaLinkedSessionDriver::new(SessionId(92), 1).unwrap();

    let run_error = run_gba_linked_session_with_driver(HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(SessionId(93)), driver).unwrap_err();

    assert_eq!(
        run_error.message(),
        "app-headless expected linked-session driver session id 93 from the run configuration, but the provided driver uses session id 92"
    );
}

#[test]
fn run_gba_linked_session_with_driver_and_input_script_rejects_out_of_range_console_targets() {
    let driver = HeadlessGbaLinkedSessionDriver::new(SessionId(94), 1).unwrap();
    let input_script = HeadlessGbaLinkedSessionInputScript::default()
        .with_pressed_keys_step(1, 0, 0x0001)
        .unwrap();

    let run_error = run_gba_linked_session_with_driver_and_input_script(
        HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(SessionId(94)),
        driver,
        input_script,
    )
    .unwrap_err();

    assert_eq!(
        run_error.message(),
        "app-headless expected owner configuration to stay within 1 attached GBA consoles, but it targeted GBA console 1"
    );
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_out_of_range_joybus_bootstrap_targets() {
    let driver = HeadlessGbaLinkedSessionDriver::new(SessionId(95), 1).unwrap();
    let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
        .with_bootstrap_target(game_boy_player_bootstrap_target(1))
        .unwrap();

    let run_error = run_gba_linked_session_with_driver_and_owner_configuration(
        HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(SessionId(95)),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        joybus_bootstrap,
        HeadlessGbaLinkedSessionJoybusModeScript::default(),
        HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
    .unwrap_err();

    assert_eq!(
        run_error.message(),
        "app-headless expected owner configuration to stay within 1 attached GBA consoles, but it targeted GBA console 1"
    );
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_blank_driver_joybus_bootstrap_targets() {
    let driver = HeadlessGbaLinkedSessionDriver::new(SessionId(108), 1).unwrap();
    let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
        .with_bootstrap_target(game_boy_player_bootstrap_target(0))
        .unwrap();

    let run_error = run_gba_linked_session_with_driver_and_owner_configuration(
        HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(SessionId(108)),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        joybus_bootstrap,
        HeadlessGbaLinkedSessionJoybusModeScript::default(),
        HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
    .unwrap_err();

    assert_eq!(
        run_error.message(),
        "app-headless cannot apply --game-boy-player-joybus-bootstrap-console for GBA console 0 to a direct driver run because that console has no preloaded program media; direct driver bootstrap requires multiboot-backed media"
    );
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_non_multiboot_driver_joybus_bootstrap_targets() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-non-multiboot-bootstrap-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
            let driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(
                SessionId(109),
                &[GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)],
            )
            .unwrap();
            let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
                .with_bootstrap_target(game_boy_player_bootstrap_target(0))
                .unwrap();

            let run_error = run_gba_linked_session_with_driver_and_owner_configuration(
                HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(SessionId(109)),
                driver,
                HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap,
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap_err();

            assert_eq!(
                run_error.message(),
                "app-headless cannot apply --game-boy-player-joybus-bootstrap-console for GBA console 0 to a direct driver run because that console booted via SkipBios instead of Multiboot"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_out_of_range_joybus_mode_targets() {
    let driver = HeadlessGbaLinkedSessionDriver::new(SessionId(96), 1).unwrap();
    let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
        .with_joybus_mode_step(1, 0, 0x0040, 0x0030)
        .unwrap();

    let run_error = run_gba_linked_session_with_driver_and_owner_configuration(
        HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(SessionId(96)),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        joybus_mode_script,
        HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
    .unwrap_err();

    assert_eq!(
        run_error.message(),
        "app-headless expected owner configuration to stay within 1 attached GBA consoles, but it targeted GBA console 1"
    );
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_joybus_mode_steps_while_pending_host_work_is_blocked() {
    let session_id = SessionId(110);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
    let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
        .with_joybus_mode_step(0, 0, 0x0040, 0x0030)
        .unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
        .unwrap();

    let run_error = run_gba_linked_session_with_driver_and_owner_configuration(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(1),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        joybus_mode_script,
        HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
    .unwrap_err();

    assert_eq!(
        run_error.message(),
        "app-headless cannot apply --joybus-mode-step for GBA console 0 at session step 0 while a pending JoyBus host command remains blocked"
    );
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_out_of_range_joybus_host_transfer_targets() {
    let driver = HeadlessGbaLinkedSessionDriver::new(SessionId(97), 1).unwrap();
    let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
        .with_joybus_host_transfer_step(1, 0, 0x0000, 0x0000, 0x1122_3344)
        .unwrap();

    let run_error = run_gba_linked_session_with_driver_and_owner_configuration(
        HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(SessionId(97)),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        HeadlessGbaLinkedSessionJoybusModeScript::default(),
        joybus_host_transfer_script,
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
    .unwrap_err();

    assert_eq!(
        run_error.message(),
        "app-headless expected owner configuration to stay within 1 attached GBA consoles, but it targeted GBA console 1"
    );
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_joybus_host_transfer_steps_while_pending_host_work_is_blocked() {
    let session_id = SessionId(111);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
    let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
        .with_joybus_host_transfer_step(0, 0, 0x0040, 0x0030, 0x5566_7788)
        .unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
        .unwrap();

    let run_error = run_gba_linked_session_with_driver_and_owner_configuration(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(1),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        HeadlessGbaLinkedSessionJoybusModeScript::default(),
        joybus_host_transfer_script,
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
    .unwrap_err();

    assert_eq!(
        run_error.message(),
        "app-headless cannot apply --joybus-host-transfer-step for GBA console 0 at session step 0 while a pending JoyBus host command remains blocked"
    );
}

#[test]
fn run_gba_linked_session_with_driver_and_scripts_rejects_out_of_range_joybus_packet_targets() {
    let driver = HeadlessGbaLinkedSessionDriver::new(SessionId(98), 1).unwrap();
    let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
        .with_joybus_packet_step(1, 0, GbaGameBoyPlayerJoybusCommand::Poll)
        .unwrap();

    let run_error = run_gba_linked_session_with_driver_and_scripts(
        HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(SessionId(98)),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        joybus_packet_script,
    )
    .unwrap_err();

    assert_eq!(
        run_error.message(),
        "app-headless expected owner configuration to stay within 1 attached GBA consoles, but it targeted GBA console 1"
    );
}

#[test]
fn run_gba_linked_session_with_driver_and_scripts_rejects_joybus_packet_steps_for_consoles_that_never_enter_joybus_mode() {
    let driver = HeadlessGbaLinkedSessionDriver::new(SessionId(112), 1).unwrap();
    let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
        .with_joybus_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Poll)
        .unwrap();

    let run_error = run_gba_linked_session_with_driver_and_scripts(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(SessionId(112))
            .with_target_session_step_count(1),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        joybus_packet_script,
    )
    .unwrap_err();

    assert_eq!(
        run_error.message(),
        "app-headless expected GBA console 0 to already be in JoyBus mode before session step 0 when --joybus-packet-step was configured"
    );
}

#[test]
fn run_gba_linked_session_with_driver_and_scripts_rejects_transfer_packet_steps_while_pending_host_work_is_blocked() {
    let session_id = SessionId(113);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
    let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
        .with_joybus_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Transfer)
        .unwrap();

    driver
        .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
        .unwrap();

    let run_error = run_gba_linked_session_with_driver_and_scripts(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(1),
        driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        joybus_packet_script,
    )
    .unwrap_err();

    assert_eq!(
        run_error.message(),
        "app-headless cannot apply --joybus-packet-step for GBA console 0 at session step 0 while a pending JoyBus host command remains blocked"
    );
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_program_load_steps_while_pending_host_work_is_blocked() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-load-pending-host-validation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(114);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 2).unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramLoadStep::new(
                        1,
                        0,
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000)),
                    )
                    .into(),
                )
                .unwrap();

            driver
                .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
                .unwrap();

            let run_error = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(2)
                    .with_target_session_step_count(1),
                driver,
                program_update_script,
                Default::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap_err();

            assert_eq!(
                run_error.message(),
                "app-headless cannot apply the step-scoped program media update for GBA console 1 at session step 0 in a direct driver run while pending JoyBus host work remains blocked on an attached console"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_clear_program_steps_while_pending_host_work_is_blocked() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-clear-pending-host-validation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(115);
            let mut driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                2,
                &[
                    None,
                    Some(HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))),
                ],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramClearStep::new(1, 0).into())
                .unwrap();

            driver
                .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
                .unwrap();

            let run_error = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(2)
                    .with_target_session_step_count(1),
                driver,
                program_update_script,
                Default::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap_err();

            assert_eq!(
                run_error.message(),
                "app-headless cannot apply --clear-program-step for GBA console 1 at session step 0 in a direct driver run while pending JoyBus host work remains blocked on an attached console"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_cartridge_save_steps_while_pending_host_work_is_blocked() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-cartridge-save-pending-host-validation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(118);
            let mut driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                2,
                &[
                    None,
                    Some(HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))),
                ],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(1, 0, Some(vec![0xA5; 0x0000_0200]), Vec::new()).into(),
                )
                .unwrap();

            driver
                .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
                .unwrap();

            let run_error = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(2)
                    .with_target_session_step_count(1),
                driver,
                program_update_script,
                Default::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap_err();

            assert_eq!(
                run_error.message(),
                "app-headless cannot apply --cartridge-save-file-step for GBA console 1 at session step 0 in a direct driver run while pending JoyBus host work remains blocked on an attached console"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_e_reader_scan_card_steps_while_pending_host_work_is_blocked() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-scan-card-pending-host-validation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(119);
            let mut driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                2,
                &[
                    None,
                    Some(HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_e_reader_test_cartridge_rom(0x0002_0000))),
                ],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(1, 0, None, vec![vec![0x12, 0x34]]).into(),
                )
                .unwrap();

            driver
                .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
                .unwrap();

            let run_error = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(2)
                    .with_target_session_step_count(1),
                driver,
                program_update_script,
                Default::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap_err();

            assert_eq!(
                run_error.message(),
                "app-headless cannot apply --e-reader-scan-card-file-step for GBA console 1 at session step 0 in a direct driver run while pending JoyBus host work remains blocked on an attached console"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_program_load_steps_while_an_attached_console_has_an_active_linked_transfer() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-load-active-transfer-validation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(116);
            let mut driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                2,
                &[
                    Some(HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(
                        build_active_normal_8_transfer_multiboot_payload(0x11, 0x4082),
                    )),
                    None,
                ],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramLoadStep::new(
                        1,
                        0,
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000)),
                    )
                    .into(),
                )
                .unwrap();

            let bootstrap_error = driver
                .step_machine_until_executed_arm7tdmi_instruction_count(0, 8)
                .unwrap_err();

            assert_eq!(
                bootstrap_error.message(),
                "gba linked session observed only 1 of 2 attached machines still reporting an active linked transfer while refreshing session-owned transfer tracking"
            );

            let run_error = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(2)
                    .with_target_session_step_count(1),
                driver,
                program_update_script,
                Default::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap_err();

            assert_eq!(
                run_error.message(),
                "app-headless cannot apply the step-scoped program media update for GBA console 1 at session step 0 in a direct driver run while an attached console remains in an active linked serial transfer"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_cartridge_save_steps_while_an_attached_console_has_an_active_linked_transfer() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-cartridge-save-active-transfer-validation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(120);
            let mut driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                2,
                &[
                    Some(HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(
                        build_active_normal_8_transfer_multiboot_payload(0x11, 0x4082),
                    )),
                    Some(HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))),
                ],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(1, 0, Some(vec![0xA5; 0x0000_0200]), Vec::new()).into(),
                )
                .unwrap();

            let bootstrap_error = driver
                .step_machine_until_executed_arm7tdmi_instruction_count(0, 8)
                .unwrap_err();

            assert_eq!(
                bootstrap_error.message(),
                "gba linked session observed only 1 of 2 attached machines still reporting an active linked transfer while refreshing session-owned transfer tracking"
            );

            let run_error = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(2)
                    .with_target_session_step_count(1),
                driver,
                program_update_script,
                Default::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap_err();

            assert_eq!(
                run_error.message(),
                "app-headless cannot apply --cartridge-save-file-step for GBA console 1 at session step 0 in a direct driver run while an attached console remains in an active linked serial transfer"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_e_reader_scan_card_steps_while_an_attached_console_has_an_active_linked_transfer() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-scan-card-active-transfer-validation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(121);
            let mut driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                2,
                &[
                    Some(HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(
                        build_active_normal_8_transfer_multiboot_payload(0x11, 0x4082),
                    )),
                    Some(HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_e_reader_test_cartridge_rom(0x0002_0000))),
                ],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(1, 0, None, vec![vec![0x12, 0x34]]).into(),
                )
                .unwrap();

            let bootstrap_error = driver
                .step_machine_until_executed_arm7tdmi_instruction_count(0, 8)
                .unwrap_err();

            assert_eq!(
                bootstrap_error.message(),
                "gba linked session observed only 1 of 2 attached machines still reporting an active linked transfer while refreshing session-owned transfer tracking"
            );

            let run_error = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(2)
                    .with_target_session_step_count(1),
                driver,
                program_update_script,
                Default::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap_err();

            assert_eq!(
                run_error.message(),
                "app-headless cannot apply --e-reader-scan-card-file-step for GBA console 1 at session step 0 in a direct driver run while an attached console remains in an active linked serial transfer"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_rejects_clear_program_steps_while_an_attached_console_has_an_active_linked_transfer() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-clear-active-transfer-validation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(117);
            let mut driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                2,
                &[
                    Some(HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(
                        build_active_normal_8_transfer_multiboot_payload(0x11, 0x4082),
                    )),
                    Some(HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))),
                ],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramClearStep::new(1, 0).into())
                .unwrap();

            let bootstrap_error = driver
                .step_machine_until_executed_arm7tdmi_instruction_count(0, 8)
                .unwrap_err();

            assert_eq!(
                bootstrap_error.message(),
                "gba linked session observed only 1 of 2 attached machines still reporting an active linked transfer while refreshing session-owned transfer tracking"
            );

            let run_error = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(2)
                    .with_target_session_step_count(1),
                driver,
                program_update_script,
                Default::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap_err();

            assert_eq!(
                run_error.message(),
                "app-headless cannot apply --clear-program-step for GBA console 1 at session step 0 in a direct driver run while an attached console remains in an active linked serial transfer"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
