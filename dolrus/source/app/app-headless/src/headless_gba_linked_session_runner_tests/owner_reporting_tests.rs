use std::fs;

use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_session_types::SessionId;

use super::super::{
    HeadlessGbaLinkedSessionAppliedInputUpdate, HeadlessGbaLinkedSessionDetailedReportEntryView, HeadlessGbaLinkedSessionRunConfiguration,
    run_gba_linked_session_program_load_requests_with_owner_configuration,
};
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
            let session_step_timeline_views = run_outcome.session_step_timeline_views();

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
                    .request()
                    .pending_command()
                    .command(),
                GbaGameBoyPlayerJoybusCommand::Transfer
            );
            assert_eq!(run_outcome.completed_frame_publication_count(), 0);
            assert_eq!(run_outcome.session_step_count(), 2);
            assert_eq!(session_step_timeline_views.len(), 2);
            assert_eq!(session_step_timeline_views[0].session_step_index(), 0);
            assert_eq!(
                session_step_timeline_views[0].applied_input_updates(),
                &[HeadlessGbaLinkedSessionAppliedInputUpdate::new(
                    0, 1, 0x0001, false
                )]
            );
            assert_eq!(
                session_step_timeline_views[0].applied_joybus_packet_updates(),
                &[game_boy_player_applied_joybus_packet_update(
                    0,
                    2,
                    GbaGameBoyPlayerJoybusCommand::Poll,
                    GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                )]
            );
            assert_eq!(
                session_step_timeline_views[0]
                    .blocked_joybus_host_work_reports()
                    .len(),
                1
            );
            assert!(
                session_step_timeline_views[0]
                    .completed_frame_publication_batch_reports()
                    .is_empty()
            );
            assert_eq!(session_step_timeline_views[1].session_step_index(), 1);
            assert_eq!(
                session_step_timeline_views[1].applied_input_updates(),
                &[HeadlessGbaLinkedSessionAppliedInputUpdate::new(
                    1, 1, 0x0000, false
                )]
            );
            assert_eq!(
                session_step_timeline_views[1].applied_joybus_packet_updates(),
                &[game_boy_player_applied_joybus_packet_update(
                    1,
                    2,
                    GbaGameBoyPlayerJoybusCommand::Poll,
                    GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                )]
            );
            assert!(
                session_step_timeline_views[1]
                    .blocked_joybus_host_work_reports()
                    .is_empty()
            );
            assert!(
                session_step_timeline_views[1]
                    .completed_frame_publication_batch_reports()
                    .is_empty()
            );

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
            let session_step_timeline_views = run_outcome.session_step_timeline_views();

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
                    .map(|pending_request| expect_game_boy_player_blocked_request(*pending_request)
                        .request()
                        .console_index())
                    .collect::<Vec<_>>(),
                vec![0, 1]
            );
            assert_eq!(
                blocked_report
                    .pending_joybus_host_command_requests()
                    .iter()
                    .map(|pending_request| {
                        expect_game_boy_player_blocked_request(*pending_request)
                            .request()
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
            assert_eq!(session_step_timeline_views.len(), 2);
            assert_eq!(session_step_timeline_views[0].session_step_index(), 0);
            assert_eq!(
                session_step_timeline_views[0].applied_input_updates(),
                &[HeadlessGbaLinkedSessionAppliedInputUpdate::new(
                    0, 1, 0x0001, false
                )]
            );
            assert_eq!(
                session_step_timeline_views[0].applied_joybus_packet_updates(),
                &[game_boy_player_applied_joybus_packet_update(
                    0,
                    2,
                    GbaGameBoyPlayerJoybusCommand::Poll,
                    GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                )]
            );
            assert_eq!(
                session_step_timeline_views[0]
                    .blocked_joybus_host_work_reports()
                    .len(),
                1
            );
            assert_eq!(
                session_step_timeline_views[0].blocked_joybus_host_work_reports()[0].pending_joybus_host_command_request_count(),
                2
            );
            assert!(
                session_step_timeline_views[0]
                    .completed_frame_publication_batch_reports()
                    .is_empty()
            );
            assert_eq!(session_step_timeline_views[1].session_step_index(), 1);
            assert_eq!(
                session_step_timeline_views[1].applied_input_updates(),
                &[HeadlessGbaLinkedSessionAppliedInputUpdate::new(
                    1, 1, 0x0000, false
                )]
            );
            assert_eq!(
                session_step_timeline_views[1].applied_joybus_packet_updates(),
                &[game_boy_player_applied_joybus_packet_update(
                    1,
                    2,
                    GbaGameBoyPlayerJoybusCommand::Poll,
                    GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                )]
            );
            assert!(
                session_step_timeline_views[1]
                    .blocked_joybus_host_work_reports()
                    .is_empty()
            );
            assert!(
                session_step_timeline_views[1]
                    .completed_frame_publication_batch_reports()
                    .is_empty()
            );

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
            let session_step_timeline_views = run_outcome.session_step_timeline_views();
            let detailed_report_entry_summary = run_outcome
                .detailed_report_entry_views()
                .iter()
                .map(|detailed_report_entry_view| match detailed_report_entry_view {
                    HeadlessGbaLinkedSessionDetailedReportEntryView::MachineLoadReport { console_index, .. } => format!("load:{console_index}"),
                    HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedProgramUpdate(applied_program_update) => {
                        format!(
                            "program:{}:{}",
                            applied_program_update.session_step_index(),
                            applied_program_update.console_index()
                        )
                    }
                    HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedInputUpdate(applied_input_update) => {
                        format!("input:{}:{}", applied_input_update.session_step_index(), applied_input_update.console_index())
                    }
                    HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusModeUpdate(applied_joybus_mode_update) => format!(
                        "mode:{}:{}",
                        applied_joybus_mode_update.session_step_index(),
                        applied_joybus_mode_update.console_index()
                    ),
                    HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusHostTransferUpdate(applied_joybus_host_transfer_update) => format!(
                        "host:{}:{}",
                        applied_joybus_host_transfer_update.session_step_index(),
                        applied_joybus_host_transfer_update.console_index()
                    ),
                    HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusPacketUpdate(applied_joybus_packet_update) => format!(
                        "packet:{}:{}",
                        applied_joybus_packet_update.session_step_index(),
                        applied_joybus_packet_update.console_index()
                    ),
                    HeadlessGbaLinkedSessionDetailedReportEntryView::BlockedJoybusHostWorkReport(blocked_joybus_host_work_report) => format!(
                        "blocked:{}:{}",
                        blocked_joybus_host_work_report.session_step_index(),
                        blocked_joybus_host_work_report.pending_joybus_host_command_request_count()
                    ),
                    HeadlessGbaLinkedSessionDetailedReportEntryView::CompletedFramePublicationBatchReport(completed_frame_publication_batch_report) => {
                        format!(
                            "frame:{:?}:{}",
                            completed_frame_publication_batch_report.session_step_index(),
                            completed_frame_publication_batch_report.completed_frame_publication_count()
                        )
                    }
                })
                .collect::<Vec<_>>();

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
            assert_eq!(session_step_timeline_views.len(), 1);
            assert_eq!(session_step_timeline_views[0].session_step_index(), 0);
            assert_eq!(
                session_step_timeline_views[0].blocked_joybus_host_work_reports()[0]
                    .pending_joybus_host_command_requests()
                    .iter()
                    .map(|pending_request| expect_game_boy_player_blocked_request(*pending_request)
                        .request()
                        .console_index())
                    .collect::<Vec<_>>(),
                vec![0, 1]
            );
            assert_eq!(
                session_step_timeline_views[0]
                    .completed_frame_publication_batch_reports()
                    .len(),
                1
            );
            assert_eq!(
                session_step_timeline_views[0].completed_frame_publication_batch_reports()[0].session_step_index(),
                Some(0)
            );
            assert!(session_step_timeline_views[0].completed_frame_publication_batch_reports()[0].completed_frame_publication_count() >= 1);
            assert_eq!(
                detailed_report_entry_summary[1..7],
                [
                    "input:0:1".to_owned(),
                    "host:0:0".to_owned(),
                    "host:0:1".to_owned(),
                    "packet:0:2".to_owned(),
                    "blocked:0:2".to_owned(),
                    format!(
                        "frame:Some(0):{}",
                        session_step_timeline_views[0].completed_frame_publication_batch_reports()[0].completed_frame_publication_count()
                    ),
                ]
            );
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
            let session_step_timeline_views = run_outcome.session_step_timeline_views();
            let detailed_report_entry_summary = run_outcome
                .detailed_report_entry_views()
                .iter()
                .map(|detailed_report_entry_view| match detailed_report_entry_view {
                    HeadlessGbaLinkedSessionDetailedReportEntryView::MachineLoadReport { console_index, .. } => format!("load:{console_index}"),
                    HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedProgramUpdate(applied_program_update) => {
                        format!(
                            "program:{}:{}",
                            applied_program_update.session_step_index(),
                            applied_program_update.console_index()
                        )
                    }
                    HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedInputUpdate(applied_input_update) => {
                        format!("input:{}:{}", applied_input_update.session_step_index(), applied_input_update.console_index())
                    }
                    HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusModeUpdate(applied_joybus_mode_update) => format!(
                        "mode:{}:{}",
                        applied_joybus_mode_update.session_step_index(),
                        applied_joybus_mode_update.console_index()
                    ),
                    HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusHostTransferUpdate(applied_joybus_host_transfer_update) => format!(
                        "host:{}:{}",
                        applied_joybus_host_transfer_update.session_step_index(),
                        applied_joybus_host_transfer_update.console_index()
                    ),
                    HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusPacketUpdate(applied_joybus_packet_update) => format!(
                        "packet:{}:{}",
                        applied_joybus_packet_update.session_step_index(),
                        applied_joybus_packet_update.console_index()
                    ),
                    HeadlessGbaLinkedSessionDetailedReportEntryView::BlockedJoybusHostWorkReport(blocked_joybus_host_work_report) => format!(
                        "blocked:{}:{}",
                        blocked_joybus_host_work_report.session_step_index(),
                        blocked_joybus_host_work_report.pending_joybus_host_command_request_count()
                    ),
                    HeadlessGbaLinkedSessionDetailedReportEntryView::CompletedFramePublicationBatchReport(completed_frame_publication_batch_report) => {
                        format!(
                            "frame:{:?}:{}",
                            completed_frame_publication_batch_report.session_step_index(),
                            completed_frame_publication_batch_report.completed_frame_publication_count()
                        )
                    }
                })
                .collect::<Vec<_>>();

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
            assert_eq!(session_step_timeline_views.len(), 1);
            assert_eq!(session_step_timeline_views[0].session_step_index(), 0);
            assert_eq!(
                session_step_timeline_views[0].blocked_joybus_host_work_reports()[0]
                    .pending_joybus_host_command_requests()
                    .iter()
                    .map(|pending_request| expect_game_boy_player_blocked_request(*pending_request)
                        .request()
                        .console_index())
                    .collect::<Vec<_>>(),
                vec![0, 1]
            );
            assert_eq!(
                session_step_timeline_views[0]
                    .completed_frame_publication_batch_reports()
                    .len(),
                1
            );
            assert_eq!(
                session_step_timeline_views[0].completed_frame_publication_batch_reports()[0].session_step_index(),
                Some(0)
            );
            assert_eq!(
                session_step_timeline_views[0].completed_frame_publication_batch_reports()[0].completed_frame_publication_count(),
                3
            );
            assert_eq!(
                detailed_report_entry_summary[3..9],
                [
                    "input:0:1".to_owned(),
                    "host:0:0".to_owned(),
                    "host:0:1".to_owned(),
                    "packet:0:2".to_owned(),
                    "blocked:0:2".to_owned(),
                    "frame:Some(0):3".to_owned(),
                ]
            );
            assert_eq!(run_outcome.first_frame_index(), Some(0));
            assert_eq!(run_outcome.last_frame_index(), Some(0));

            fs::remove_dir_all(&temporary_directory).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}
