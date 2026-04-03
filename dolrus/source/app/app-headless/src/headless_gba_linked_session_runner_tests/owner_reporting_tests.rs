use std::fs;

use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_session_types::SessionId;

use super::super::{
    HeadlessGbaLinkedSessionAppliedInputUpdate, HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_program_load_requests_with_owner_configuration,
};
use crate::headless_gba_linked_session_applied_joybus_packet_update::HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_test_media::{build_branch_to_self_multiboot_payload, build_branch_to_self_test_bios, build_test_cartridge_rom};

use super::test_support::{
    HeadlessGbaLinkedSessionJoybusHostTransferScriptTestExt, HeadlessGbaLinkedSessionJoybusPacketScriptTestExt, create_temporary_media_directory,
    expect_game_boy_player_blocked_request, expect_game_boy_player_serviced_command, game_boy_player_applied_joybus_packet_update,
    game_boy_player_bootstrap_target,
};

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_keeps_multi_step_reports_stable_for_mixed_media_bootstrap_sessions() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-multi-step-owner-automation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let temporary_directory = create_temporary_media_directory("runner-multi-step-owner-automation");
            let console_0_bios_file_path = temporary_directory.join("console-0-bios.bin");
            let console_0_cartridge_rom_file_path = temporary_directory.join("console-0.gba");
            let console_0_multiboot_file_path = temporary_directory.join("console-0.mb");
            let console_1_cartridge_rom_file_path = temporary_directory.join("console-1.gba");
            let console_1_multiboot_file_path = temporary_directory.join("console-1.mb");

            fs::write(&console_0_bios_file_path, build_branch_to_self_test_bios()).unwrap();
            fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
            fs::write(&console_0_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
            fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
            fs::write(&console_1_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();

            let session_id = SessionId(105);
            let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_machine_count(3)
                .with_target_session_step_count(2)
                .with_elapsed_cycles_per_step(0);
            let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
                .with_bootstrap_target(game_boy_player_bootstrap_target(2))
                .unwrap();
            let owned_program_load_requests = HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_bios_file_path(0, console_0_bios_file_path.display().to_string())
                .unwrap()
                .with_cartridge_rom_file_path(0, console_0_cartridge_rom_file_path.display().to_string())
                .unwrap()
                .with_multiboot_ewram_payload_file_path(0, console_0_multiboot_file_path.display().to_string())
                .unwrap()
                .with_cartridge_rom_file_path(1, console_1_cartridge_rom_file_path.display().to_string())
                .unwrap()
                .with_multiboot_ewram_payload_file_path(1, console_1_multiboot_file_path.display().to_string())
                .unwrap()
                .load_program_request_slots(3)
                .unwrap();
            let input_script = HeadlessGbaLinkedSessionInputScript::default()
                .with_pressed_keys_step(1, 0, 0x0001)
                .unwrap()
                .with_pressed_keys_step(1, 1, 0x0000)
                .unwrap();
            let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
                .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
                .unwrap()
                .with_joybus_host_transfer_step(1, 0, 0x0040, 0x0030, 0x5566_7788)
                .unwrap();
            let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
                .with_joybus_packet_step(2, 0, GbaGameBoyPlayerJoybusCommand::Poll)
                .unwrap()
                .with_joybus_packet_step(2, 1, GbaGameBoyPlayerJoybusCommand::Poll)
                .unwrap();

            let run_outcome = run_gba_linked_session_program_load_requests_with_owner_configuration(
                configuration,
                owned_program_load_requests,
                input_script,
                joybus_bootstrap,
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script,
                joybus_packet_script,
            )
            .unwrap();

            assert_eq!(run_outcome.initial_machine_load_report_count(), 3);
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(0).unwrap().boot_path()), "Bios");
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(1).unwrap().boot_path()), "SkipBios");
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(2).unwrap().boot_path()), "Multiboot");
            assert_eq!(run_outcome.applied_input_update_count(), 2);
            assert_eq!(
                run_outcome.applied_input_updates(),
                &[
                    HeadlessGbaLinkedSessionAppliedInputUpdate::new(0, 1, 0x0001, false),
                    HeadlessGbaLinkedSessionAppliedInputUpdate::new(1, 1, 0x0000, false),
                ]
            );
            assert_eq!(run_outcome.applied_joybus_packet_update_count(), 2);
            assert_eq!(
                run_outcome.applied_joybus_packet_updates(),
                &[
                    game_boy_player_applied_joybus_packet_update(
                        0,
                        2,
                        GbaGameBoyPlayerJoybusCommand::Poll,
                        GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                    ),
                    game_boy_player_applied_joybus_packet_update(
                        1,
                        2,
                        GbaGameBoyPlayerJoybusCommand::Poll,
                        GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                    ),
                ]
            );
            assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
            assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
            assert_eq!(
                expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0],)
                    .pending_command()
                    .command(),
                GbaGameBoyPlayerJoybusCommand::Transfer
            );
            assert_eq!(run_outcome.completed_frame_publication_count(), 0);
            assert_eq!(run_outcome.session_step_count(), 2);

            fs::remove_dir_all(&temporary_directory).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_keeps_multi_console_blocked_joybus_batches_stable_for_mixed_media_bootstrap_sessions() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-multi-console-blocked-joybus-batch-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let temporary_directory = create_temporary_media_directory("runner-multi-console-blocked-joybus-batch");
            let console_0_bios_file_path = temporary_directory.join("console-0-bios.bin");
            let console_0_cartridge_rom_file_path = temporary_directory.join("console-0.gba");
            let console_0_multiboot_file_path = temporary_directory.join("console-0.mb");
            let console_1_cartridge_rom_file_path = temporary_directory.join("console-1.gba");
            let console_1_multiboot_file_path = temporary_directory.join("console-1.mb");

            fs::write(&console_0_bios_file_path, build_branch_to_self_test_bios()).unwrap();
            fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
            fs::write(&console_0_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
            fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
            fs::write(&console_1_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();

            let session_id = SessionId(109);
            let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_machine_count(3)
                .with_target_session_step_count(2)
                .with_elapsed_cycles_per_step(0);
            let input_script = HeadlessGbaLinkedSessionInputScript::default()
                .with_pressed_keys_step(1, 0, 0x0001)
                .unwrap()
                .with_pressed_keys_step(1, 1, 0x0000)
                .unwrap();
            let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
                .with_bootstrap_target(game_boy_player_bootstrap_target(2))
                .unwrap();
            let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
                .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
                .unwrap()
                .with_joybus_host_transfer_step(1, 0, 0x0040, 0x0030, 0x5566_7788)
                .unwrap();
            let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
                .with_joybus_packet_step(2, 0, GbaGameBoyPlayerJoybusCommand::Poll)
                .unwrap()
                .with_joybus_packet_step(2, 1, GbaGameBoyPlayerJoybusCommand::Poll)
                .unwrap();
            let owned_program_load_requests = HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_bios_file_path(0, console_0_bios_file_path.display().to_string())
                .unwrap()
                .with_cartridge_rom_file_path(0, console_0_cartridge_rom_file_path.display().to_string())
                .unwrap()
                .with_multiboot_ewram_payload_file_path(0, console_0_multiboot_file_path.display().to_string())
                .unwrap()
                .with_cartridge_rom_file_path(1, console_1_cartridge_rom_file_path.display().to_string())
                .unwrap()
                .with_multiboot_ewram_payload_file_path(1, console_1_multiboot_file_path.display().to_string())
                .unwrap()
                .load_program_request_slots(3)
                .unwrap();
            let run_outcome = run_gba_linked_session_program_load_requests_with_owner_configuration(
                configuration,
                owned_program_load_requests,
                input_script,
                joybus_bootstrap,
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script,
                joybus_packet_script,
            )
            .unwrap();
            let blocked_report = &run_outcome.blocked_joybus_host_work_reports()[0];

            assert_eq!(run_outcome.initial_machine_load_report_count(), 3);
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(0).unwrap().boot_path()), "Bios");
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(1).unwrap().boot_path()), "SkipBios");
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(2).unwrap().boot_path()), "Multiboot");
            assert_eq!(run_outcome.applied_input_update_count(), 2);
            assert_eq!(
                run_outcome.applied_input_updates(),
                &[
                    HeadlessGbaLinkedSessionAppliedInputUpdate::new(0, 1, 0x0001, false),
                    HeadlessGbaLinkedSessionAppliedInputUpdate::new(1, 1, 0x0000, false),
                ]
            );
            assert_eq!(run_outcome.applied_joybus_packet_update_count(), 2);
            assert_eq!(
                run_outcome.applied_joybus_packet_updates(),
                &[
                    game_boy_player_applied_joybus_packet_update(
                        0,
                        2,
                        GbaGameBoyPlayerJoybusCommand::Poll,
                        GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                    ),
                    game_boy_player_applied_joybus_packet_update(
                        1,
                        2,
                        GbaGameBoyPlayerJoybusCommand::Poll,
                        GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                    ),
                ]
            );
            assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
            assert_eq!(blocked_report.session_step_index(), 0);
            assert_eq!(blocked_report.pending_joybus_host_command_request_count(), 2);
            assert_eq!(
                blocked_report
                    .pending_joybus_host_command_requests()
                    .iter()
                    .map(|pending_request| expect_game_boy_player_blocked_request(*pending_request).console_index())
                    .collect::<Vec<_>>(),
                vec![0, 1]
            );
            assert_eq!(
                blocked_report
                    .pending_joybus_host_command_requests()
                    .iter()
                    .map(|pending_request| {
                        expect_game_boy_player_blocked_request(*pending_request)
                            .pending_command()
                            .command()
                    })
                    .collect::<Vec<_>>(),
                vec![
                    GbaGameBoyPlayerJoybusCommand::Transfer,
                    GbaGameBoyPlayerJoybusCommand::Transfer
                ]
            );
            assert_eq!(blocked_report.serviced_joybus_commands().len(), 2);
            assert_eq!(
                expect_game_boy_player_serviced_command(blocked_report.serviced_joybus_commands()[0]).response(),
                GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: 0x1122_3344,
                    status: 0x08,
                }
            );
            assert_eq!(
                expect_game_boy_player_serviced_command(blocked_report.serviced_joybus_commands()[1]).response(),
                GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: 0x5566_7788,
                    status: 0x38,
                }
            );
            assert_eq!(run_outcome.completed_frame_publication_count(), 0);
            assert_eq!(run_outcome.session_step_count(), 2);

            fs::remove_dir_all(&temporary_directory).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_groups_non_transfer_joybus_packets_with_same_step_mixed_media_blocked_transfer_reports() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-mixed-media-non-transfer-joybus-owner-report-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let temporary_directory = create_temporary_media_directory("runner-mixed-media-non-transfer-joybus-owner-report");
            let console_0_bios_file_path = temporary_directory.join("console-0-bios.bin");
            let console_0_cartridge_rom_file_path = temporary_directory.join("console-0.gba");
            let console_0_multiboot_file_path = temporary_directory.join("console-0.mb");
            let console_1_cartridge_rom_file_path = temporary_directory.join("console-1.gba");
            let console_1_multiboot_file_path = temporary_directory.join("console-1.mb");

            fs::write(&console_0_bios_file_path, build_branch_to_self_test_bios()).unwrap();
            fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
            fs::write(&console_0_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
            fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
            fs::write(&console_1_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();

            let owned_program_load_requests = HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_bios_file_path(0, console_0_bios_file_path.display().to_string())
                .unwrap()
                .with_cartridge_rom_file_path(0, console_0_cartridge_rom_file_path.display().to_string())
                .unwrap()
                .with_multiboot_ewram_payload_file_path(0, console_0_multiboot_file_path.display().to_string())
                .unwrap()
                .with_cartridge_rom_file_path(1, console_1_cartridge_rom_file_path.display().to_string())
                .unwrap()
                .with_multiboot_ewram_payload_file_path(1, console_1_multiboot_file_path.display().to_string())
                .unwrap()
                .load_program_request_slots(3)
                .unwrap();

            for (command, session_id) in [
                (GbaGameBoyPlayerJoybusCommand::Reset, SessionId(112)),
                (GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x5566_7788 }, SessionId(113)),
            ] {
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(3)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0);
                let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
                    .with_bootstrap_target(game_boy_player_bootstrap_target(2))
                    .unwrap();
                let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
                    .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
                    .unwrap()
                    .with_joybus_host_transfer_step(1, 0, 0x0040, 0x0030, 0x5566_7788)
                    .unwrap();
                let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
                    .with_joybus_packet_step(2, 0, command)
                    .unwrap();

                let run_outcome = run_gba_linked_session_program_load_requests_with_owner_configuration(
                    configuration,
                    owned_program_load_requests.clone(),
                    HeadlessGbaLinkedSessionInputScript::default(),
                    joybus_bootstrap,
                    HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    joybus_host_transfer_script,
                    joybus_packet_script,
                )
                .unwrap();
                let session_step_views = run_outcome.session_step_views().collect::<Vec<_>>();
                let step_0_view = session_step_views[0];
                let applied_packet_update = match step_0_view.applied_joybus_packet_updates()[0] {
                    HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::GameBoyPlayer(applied_packet_update) => applied_packet_update,
                };
                let blocked_report = &step_0_view.blocked_joybus_host_work_reports()[0];

                assert_eq!(run_outcome.initial_machine_load_report_count(), 3);
                assert_eq!(run_outcome.applied_input_update_count(), 0);
                assert_eq!(run_outcome.applied_joybus_packet_update_count(), 1);
                assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
                assert_eq!(run_outcome.session_step_count(), 1);

                assert_eq!(session_step_views.len(), 1);
                assert_eq!(step_0_view.applied_joybus_packet_updates().len(), 1);
                assert_eq!(applied_packet_update.session_step_index(), 0);
                assert_eq!(applied_packet_update.console_index(), 2);
                assert_eq!(applied_packet_update.command(), command);
                match (command, applied_packet_update.response()) {
                    (GbaGameBoyPlayerJoybusCommand::Reset, GbaGameBoyPlayerJoybusResponse::Status { .. }) => {}
                    (GbaGameBoyPlayerJoybusCommand::Receive { .. }, GbaGameBoyPlayerJoybusResponse::ReceiveStatus { .. }) => {}
                    (unexpected_command, unexpected_response) => panic!(
                        "unexpected JoyBus packet response pairing for {:?}: {:?}",
                        unexpected_command, unexpected_response
                    ),
                }

                assert_eq!(step_0_view.blocked_joybus_host_work_reports().len(), 1);
                assert_eq!(blocked_report.session_step_index(), 0);
                assert_eq!(blocked_report.pending_joybus_host_command_request_count(), 2);
                assert_eq!(
                    blocked_report
                        .pending_joybus_host_command_requests()
                        .iter()
                        .map(|pending_request| expect_game_boy_player_blocked_request(*pending_request).console_index())
                        .collect::<Vec<_>>(),
                    vec![0, 1]
                );
                assert_eq!(
                    blocked_report
                        .pending_joybus_host_command_requests()
                        .iter()
                        .map(|pending_request| {
                            expect_game_boy_player_blocked_request(*pending_request)
                                .pending_command()
                                .command()
                        })
                        .collect::<Vec<_>>(),
                    vec![
                        GbaGameBoyPlayerJoybusCommand::Transfer,
                        GbaGameBoyPlayerJoybusCommand::Transfer
                    ]
                );
                assert_eq!(blocked_report.serviced_joybus_commands().len(), 2);
                assert_eq!(
                    expect_game_boy_player_serviced_command(blocked_report.serviced_joybus_commands()[0]).response(),
                    GbaGameBoyPlayerJoybusResponse::TransferData {
                        transmit_data: 0x1122_3344,
                        status: 0x08,
                    }
                );
                assert_eq!(
                    expect_game_boy_player_serviced_command(blocked_report.serviced_joybus_commands()[1]).response(),
                    GbaGameBoyPlayerJoybusResponse::TransferData {
                        transmit_data: 0x5566_7788,
                        status: 0x38,
                    }
                );
            }

            fs::remove_dir_all(&temporary_directory).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_keeps_multi_console_blocked_joybus_batches_ahead_of_same_step_frame_publications_for_bootstrap_sessions()
 {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-multi-console-blocked-joybus-frame-order-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(110);
            let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_machine_count(3);
            let input_script = HeadlessGbaLinkedSessionInputScript::default()
                .with_pressed_keys_step(1, 0, 0x0001)
                .unwrap();
            let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
                .with_bootstrap_target(game_boy_player_bootstrap_target(2))
                .unwrap();
            let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
                .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
                .unwrap()
                .with_joybus_host_transfer_step(1, 0, 0x0040, 0x0030, 0x5566_7788)
                .unwrap();
            let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
                .with_joybus_packet_step(2, 0, GbaGameBoyPlayerJoybusCommand::Poll)
                .unwrap();
            let run_outcome = run_gba_linked_session_program_load_requests_with_owner_configuration(
                configuration,
                vec![None, None, None],
                input_script,
                joybus_bootstrap,
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script,
                joybus_packet_script,
            )
            .unwrap();

            assert_eq!(run_outcome.initial_machine_load_report_count(), 1);
            assert!(run_outcome.initial_machine_load_report(0).is_none());
            assert!(run_outcome.initial_machine_load_report(1).is_none());
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(2).unwrap().boot_path()), "Multiboot");
            assert_eq!(
                run_outcome.applied_input_updates(),
                &[HeadlessGbaLinkedSessionAppliedInputUpdate::new(
                    0, 1, 0x0001, false
                )]
            );
            assert_eq!(
                run_outcome.applied_joybus_packet_updates(),
                &[game_boy_player_applied_joybus_packet_update(
                    0,
                    2,
                    GbaGameBoyPlayerJoybusCommand::Poll,
                    GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                )]
            );
            assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
            assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
            assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_request_count(), 2);
            assert_eq!(run_outcome.session_step_count(), 1);
            assert_eq!(
                run_outcome.blocked_joybus_host_work_reports()[0]
                    .pending_joybus_host_command_requests()
                    .iter()
                    .map(|pending_request| expect_game_boy_player_blocked_request(*pending_request).console_index())
                    .collect::<Vec<_>>(),
                vec![0, 1]
            );
            assert_eq!(run_outcome.completed_frame_publication_batch_reports().len(), 1);
            assert_eq!(run_outcome.completed_frame_publication_batch_reports()[0].session_step_index(), Some(0));
            assert!(run_outcome.completed_frame_publication_batch_reports()[0].completed_frame_publication_count() >= 1);
            assert_eq!(run_outcome.first_frame_index(), Some(0));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_keeps_mixed_media_blocked_joybus_batches_ahead_of_same_step_frame_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-mixed-media-joybus-frame-order-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let temporary_directory = create_temporary_media_directory("runner-mixed-media-joybus-frame-order");
            let console_0_bios_file_path = temporary_directory.join("console-0-bios.bin");
            let console_0_cartridge_rom_file_path = temporary_directory.join("console-0.gba");
            let console_0_multiboot_file_path = temporary_directory.join("console-0.mb");
            let console_1_cartridge_rom_file_path = temporary_directory.join("console-1.gba");
            let console_1_multiboot_file_path = temporary_directory.join("console-1.mb");

            fs::write(&console_0_bios_file_path, build_branch_to_self_test_bios()).unwrap();
            fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
            fs::write(&console_0_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
            fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
            fs::write(&console_1_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();

            let session_id = SessionId(111);
            let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_machine_count(3);
            let input_script = HeadlessGbaLinkedSessionInputScript::default()
                .with_pressed_keys_step(1, 0, 0x0001)
                .unwrap();
            let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
                .with_bootstrap_target(game_boy_player_bootstrap_target(2))
                .unwrap();
            let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
                .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
                .unwrap()
                .with_joybus_host_transfer_step(1, 0, 0x0040, 0x0030, 0x5566_7788)
                .unwrap();
            let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
                .with_joybus_packet_step(2, 0, GbaGameBoyPlayerJoybusCommand::Poll)
                .unwrap();
            let owned_program_load_requests = HeadlessGbaLinkedSessionProgramLoadFiles::default()
                .with_bios_file_path(0, console_0_bios_file_path.display().to_string())
                .unwrap()
                .with_cartridge_rom_file_path(0, console_0_cartridge_rom_file_path.display().to_string())
                .unwrap()
                .with_multiboot_ewram_payload_file_path(0, console_0_multiboot_file_path.display().to_string())
                .unwrap()
                .with_cartridge_rom_file_path(1, console_1_cartridge_rom_file_path.display().to_string())
                .unwrap()
                .with_multiboot_ewram_payload_file_path(1, console_1_multiboot_file_path.display().to_string())
                .unwrap()
                .load_program_request_slots(3)
                .unwrap();
            let run_outcome = run_gba_linked_session_program_load_requests_with_owner_configuration(
                configuration,
                owned_program_load_requests,
                input_script,
                joybus_bootstrap,
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                joybus_host_transfer_script,
                joybus_packet_script,
            )
            .unwrap();

            assert_eq!(run_outcome.initial_machine_load_report_count(), 3);
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(0).unwrap().boot_path()), "Bios");
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(1).unwrap().boot_path()), "SkipBios");
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(2).unwrap().boot_path()), "Multiboot");
            assert_eq!(
                run_outcome.applied_input_updates(),
                &[HeadlessGbaLinkedSessionAppliedInputUpdate::new(
                    0, 1, 0x0001, false
                )]
            );
            assert_eq!(
                run_outcome.applied_joybus_packet_updates(),
                &[game_boy_player_applied_joybus_packet_update(
                    0,
                    2,
                    GbaGameBoyPlayerJoybusCommand::Poll,
                    GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                )]
            );
            assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
            assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
            assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_request_count(), 2);
            assert_eq!(run_outcome.completed_frame_publication_count(), 3);
            assert_eq!(run_outcome.session_step_count(), 1);
            assert_eq!(
                run_outcome.blocked_joybus_host_work_reports()[0]
                    .pending_joybus_host_command_requests()
                    .iter()
                    .map(|pending_request| expect_game_boy_player_blocked_request(*pending_request).console_index())
                    .collect::<Vec<_>>(),
                vec![0, 1]
            );
            assert_eq!(run_outcome.completed_frame_publication_batch_reports().len(), 1);
            assert_eq!(run_outcome.completed_frame_publication_batch_reports()[0].session_step_index(), Some(0));
            assert_eq!(
                run_outcome.completed_frame_publication_batch_reports()[0].completed_frame_publication_count(),
                3
            );
            assert_eq!(run_outcome.first_frame_index(), Some(0));
            assert_eq!(run_outcome.last_frame_index(), Some(0));

            fs::remove_dir_all(&temporary_directory).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}
