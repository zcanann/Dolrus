use common_errors::DolrusError;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_gba_loader::GbaProgramLoadRequest;
use emulation_session_types::SessionId;

use super::{
    HeadlessGbaLinkedSessionAppliedInputUpdate, HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionAppliedJoybusModeUpdate,
    HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionDetailedReportEntryView,
    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate,
    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionRunConfiguration, HeadlessGbaLinkedSessionRunMode,
    run_gba_linked_session, run_gba_linked_session_driver_on_emulation_thread, run_gba_linked_session_program_load_requests_on_emulation_thread,
    run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration,
    run_gba_linked_session_program_load_requests_with_owner_configuration, run_gba_linked_session_with_driver,
    run_gba_linked_session_with_driver_and_input_script, run_gba_linked_session_with_driver_and_owner_configuration,
    run_gba_linked_session_with_driver_and_scripts, run_gba_linked_session_with_owner_configuration,
};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest, HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest,
    HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand, HeadlessGbaLinkedSessionServicedJoybusCommand,
};
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget, HeadlessGbaLinkedSessionJoybusBootstrap,
};
use crate::headless_gba_linked_session_joybus_host_transfer_script::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep, HeadlessGbaLinkedSessionJoybusHostTransferScript,
    HeadlessGbaLinkedSessionJoybusHostTransferStep,
};
use crate::headless_gba_linked_session_joybus_mode_script::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep, HeadlessGbaLinkedSessionJoybusModeScript, HeadlessGbaLinkedSessionJoybusModeStep,
};
use crate::headless_gba_linked_session_joybus_packet_script::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep, HeadlessGbaLinkedSessionJoybusPacketScript, HeadlessGbaLinkedSessionJoybusPacketStep,
};
use crate::headless_gba_linked_session_program_load_files::{HeadlessGbaLinkedSessionProgramLoadFiles, HeadlessOwnedGbaProgramLoadRequest};
use crate::headless_gba_test_media::{build_branch_to_self_multiboot_payload, build_branch_to_self_test_bios, build_test_cartridge_rom};

#[test]
fn run_gba_linked_session_returns_frame_details_when_publications_are_requested() {
    let run_outcome = run_gba_linked_session(HeadlessGbaLinkedSessionRunConfiguration::default()).unwrap();

    assert_eq!(run_outcome.session_id(), SessionId(0));
    assert_eq!(run_outcome.attached_console_count(), 1);
    assert_eq!(run_outcome.machine_load_report_count(), 0);
    assert_eq!(run_outcome.applied_input_update_count(), 0);
    assert_eq!(run_outcome.applied_joybus_packet_update_count(), 0);
    assert_eq!(run_outcome.completed_frame_publication_count(), 1);
    assert_eq!(run_outcome.completed_frame_publication_batch_reports().len(), 1);
    assert_eq!(run_outcome.completed_frame_publication_batch_reports()[0].session_step_index(), Some(0));
    assert_eq!(run_outcome.completed_frame_publications().len(), 1);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
    assert_eq!(run_outcome.session_step_count(), 1);
    assert_eq!(run_outcome.first_frame_index(), Some(0));
    assert_eq!(run_outcome.last_frame_index(), Some(0));
    assert_eq!(run_outcome.first_frame_captured_scanline_count(), Some(160));
}

#[test]
fn run_gba_linked_session_allows_zero_publication_targets_without_frame_details() {
    let run_outcome = run_gba_linked_session(HeadlessGbaLinkedSessionRunConfiguration::default().with_target_completed_frame_publication_count(0)).unwrap();

    assert_eq!(run_outcome.session_id(), SessionId(0));
    assert_eq!(run_outcome.attached_console_count(), 1);
    assert_eq!(run_outcome.machine_load_report_count(), 0);
    assert_eq!(run_outcome.applied_input_update_count(), 0);
    assert_eq!(run_outcome.applied_joybus_packet_update_count(), 0);
    assert_eq!(run_outcome.completed_frame_publication_count(), 0);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
    assert_eq!(run_outcome.session_step_count(), 0);
    assert_eq!(run_outcome.first_frame_index(), None);
    assert_eq!(run_outcome.last_frame_index(), None);
    assert_eq!(run_outcome.first_frame_captured_scanline_count(), None);
}

#[test]
fn run_gba_linked_session_respects_fixed_step_batch_mode() {
    let run_outcome = run_gba_linked_session(HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(2)).unwrap();

    assert_eq!(run_outcome.session_id(), SessionId(0));
    assert_eq!(run_outcome.attached_console_count(), 1);
    assert_eq!(run_outcome.machine_load_report_count(), 0);
    assert_eq!(run_outcome.applied_input_update_count(), 0);
    assert_eq!(run_outcome.applied_joybus_packet_update_count(), 0);
    assert_eq!(run_outcome.completed_frame_publication_count(), 1);
    assert_eq!(run_outcome.completed_frame_publication_batch_reports().len(), 1);
    assert_eq!(run_outcome.completed_frame_publication_batch_reports()[0].session_step_index(), Some(0));
    assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
    assert_eq!(run_outcome.session_step_count(), 2);
    assert_eq!(run_outcome.first_frame_index(), Some(0));
    assert_eq!(run_outcome.last_frame_index(), Some(0));
    assert_eq!(run_outcome.first_frame_captured_scanline_count(), Some(160));
}

#[test]
fn default_run_configuration_targets_completed_frame_publications() {
    assert_eq!(
        HeadlessGbaLinkedSessionRunConfiguration::default().run_mode(),
        HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
            target_completed_frame_publication_count: 1,
        }
    );
}

#[test]
fn run_gba_linked_session_with_driver_preserves_per_console_load_reports() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-load-report-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(91);
            let bios_bytes = vec![0u8; 0x0000_4000];
            let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
            let driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes),
                    GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes),
                ],
            )
            .unwrap();
            let run_outcome = run_gba_linked_session_driver_on_emulation_thread(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(2)
                    .with_target_completed_frame_publication_count(0),
                driver,
            )
            .unwrap();

            assert_eq!(run_outcome.session_id(), session_id);
            assert_eq!(run_outcome.attached_console_count(), 2);
            assert_eq!(run_outcome.machine_load_report_count(), 2);
            assert_eq!(run_outcome.applied_input_update_count(), 0);
            assert_eq!(run_outcome.applied_joybus_packet_update_count(), 0);
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(0).unwrap().boot_path()), "Bios");
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(1).unwrap().boot_path()), "Multiboot");
            assert!(
                run_outcome
                    .machine_load_report(0)
                    .unwrap()
                    .firmware_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .machine_load_report(1)
                    .unwrap()
                    .cartridge_metadata()
                    .is_none()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_program_load_requests_preserve_mixed_media_boot_precedence() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-mixed-media-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let temporary_directory = create_temporary_media_directory("runner-mixed-media");
            let console_0_bios_file_path = temporary_directory.join("console-0-bios.bin");
            let console_0_cartridge_rom_file_path = temporary_directory.join("console-0.gba");
            let console_0_multiboot_file_path = temporary_directory.join("console-0.mb");
            let console_1_cartridge_rom_file_path = temporary_directory.join("console-1.gba");
            let console_1_multiboot_file_path = temporary_directory.join("console-1.mb");
            let console_2_multiboot_file_path = temporary_directory.join("console-2.mb");

            fs::write(&console_0_bios_file_path, build_branch_to_self_test_bios()).unwrap();
            fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
            fs::write(&console_0_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
            fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
            fs::write(&console_1_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
            fs::write(&console_2_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();

            let session_id = SessionId(104);
            let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_machine_count(3)
                .with_target_completed_frame_publication_count(0);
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
                .with_multiboot_ewram_payload_file_path(2, console_2_multiboot_file_path.display().to_string())
                .unwrap()
                .load_program_request_slots(3)
                .unwrap();

            let run_outcome = run_gba_linked_session_program_load_requests_on_emulation_thread(configuration, owned_program_load_requests).unwrap();

            assert_eq!(run_outcome.machine_load_report_count(), 3);
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(0).unwrap().boot_path()), "Bios");
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(1).unwrap().boot_path()), "SkipBios");
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(2).unwrap().boot_path()), "Multiboot");
            assert!(
                run_outcome
                    .machine_load_report(0)
                    .unwrap()
                    .firmware_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .machine_load_report(0)
                    .unwrap()
                    .cartridge_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .machine_load_report(1)
                    .unwrap()
                    .firmware_metadata()
                    .is_none()
            );
            assert!(
                run_outcome
                    .machine_load_report(1)
                    .unwrap()
                    .cartridge_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .machine_load_report(2)
                    .unwrap()
                    .cartridge_metadata()
                    .is_none()
            );

            fs::remove_dir_all(&temporary_directory).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_program_load_requests_expose_cartridge_save_bytes_after_run() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-cartridge-save-bytes-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let temporary_directory = create_temporary_media_directory("runner-cartridge-save-bytes");
            let cartridge_rom_file_path = temporary_directory.join("console-0.gba");
            let cartridge_save_file_path = temporary_directory.join("console-0.sav");

            let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
            let mut cartridge_save_bytes = vec![0xFF; 0x0000_8000];
            cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
            cartridge_save_bytes[0x1234] = 0x5A;
            cartridge_save_bytes[0x7FFF] = 0xC3;

            fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();
            fs::write(&cartridge_save_file_path, &cartridge_save_bytes).unwrap();

            let run_outcome = run_gba_linked_session_program_load_requests_on_emulation_thread(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(SessionId(106))
                    .with_target_completed_frame_publication_count(0),
                HeadlessGbaLinkedSessionProgramLoadFiles::default()
                    .with_cartridge_rom_file_path(0, cartridge_rom_file_path.display().to_string())
                    .unwrap()
                    .with_cartridge_save_file_path(0, cartridge_save_file_path.display().to_string())
                    .unwrap()
                    .load_program_request_slots(1)
                    .unwrap(),
            )
            .unwrap();

            assert_eq!(run_outcome.cartridge_save_bytes(0), Some(cartridge_save_bytes.as_slice()));

            fs::remove_dir_all(&temporary_directory).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_program_load_requests_preserve_mixed_media_boot_precedence_while_bootstrapping_joybus_for_a_blank_console() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-mixed-media-joybus-bootstrap-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let temporary_directory = create_temporary_media_directory("runner-mixed-media-joybus-bootstrap");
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

            let session_id = SessionId(108);
            let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_machine_count(3)
                .with_target_session_step_count(1)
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

            let run_outcome = run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration(
                configuration,
                owned_program_load_requests,
                HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap,
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default()
                    .with_joybus_packet_step(2, 0, GbaGameBoyPlayerJoybusCommand::Poll)
                    .unwrap(),
            )
            .unwrap();

            assert_eq!(run_outcome.machine_load_report_count(), 3);
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(0).unwrap().boot_path()), "Bios");
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(1).unwrap().boot_path()), "SkipBios");
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(2).unwrap().boot_path()), "Multiboot");
            assert!(
                run_outcome
                    .machine_load_report(0)
                    .unwrap()
                    .firmware_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .machine_load_report(0)
                    .unwrap()
                    .cartridge_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .machine_load_report(1)
                    .unwrap()
                    .firmware_metadata()
                    .is_none()
            );
            assert!(
                run_outcome
                    .machine_load_report(1)
                    .unwrap()
                    .cartridge_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .machine_load_report(2)
                    .unwrap()
                    .firmware_metadata()
                    .is_none()
            );
            assert!(
                run_outcome
                    .machine_load_report(2)
                    .unwrap()
                    .cartridge_metadata()
                    .is_none()
            );
            assert_eq!(run_outcome.applied_input_update_count(), 0);
            assert_eq!(run_outcome.applied_joybus_packet_update_count(), 1);
            assert_eq!(
                run_outcome.applied_joybus_packet_updates(),
                &[game_boy_player_applied_joybus_packet_update(
                    0,
                    2,
                    GbaGameBoyPlayerJoybusCommand::Poll,
                    GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                )]
            );
            assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
            assert_eq!(run_outcome.session_step_count(), 1);

            fs::remove_dir_all(&temporary_directory).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_program_load_requests_with_owner_configuration_expands_bootstrap_only_sparse_slots_to_machine_count() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-bootstrap-only-sparse-slots-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(111);
            let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_machine_count(3)
                .with_target_session_step_count(1)
                .with_elapsed_cycles_per_step(0);
            let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
                .with_bootstrap_target(game_boy_player_bootstrap_target(2))
                .unwrap();

            let run_outcome = run_gba_linked_session_program_load_requests_with_owner_configuration(
                configuration,
                Vec::new(),
                HeadlessGbaLinkedSessionInputScript::default(),
                joybus_bootstrap,
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default()
                    .with_joybus_packet_step(2, 0, GbaGameBoyPlayerJoybusCommand::Poll)
                    .unwrap(),
            )
            .unwrap();

            assert_eq!(run_outcome.attached_console_count(), 3);
            assert_eq!(run_outcome.machine_load_report_count(), 1);
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(2).unwrap().boot_path()), "Multiboot");
            assert!(run_outcome.machine_load_report(0).is_none());
            assert!(run_outcome.machine_load_report(1).is_none());
            assert_eq!(run_outcome.applied_input_update_count(), 0);
            assert_eq!(run_outcome.applied_joybus_packet_update_count(), 1);
            assert_eq!(
                run_outcome.applied_joybus_packet_updates(),
                &[game_boy_player_applied_joybus_packet_update(
                    0,
                    2,
                    GbaGameBoyPlayerJoybusCommand::Poll,
                    GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                )]
            );
            assert_eq!(run_outcome.session_step_count(), 1);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_program_load_requests_rejects_joybus_bootstrap_media_conflicts() {
    let session_id = SessionId(112);
    let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
        .with_session_id(session_id)
        .with_machine_count(1)
        .with_target_completed_frame_publication_count(0);
    let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
        .with_bootstrap_target(game_boy_player_bootstrap_target(0))
        .unwrap();
    let owned_program_load_requests = vec![Some(
        HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(build_branch_to_self_multiboot_payload()),
    )];

    let run_error = run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration(
        configuration,
        owned_program_load_requests,
        HeadlessGbaLinkedSessionInputScript::default(),
        joybus_bootstrap,
        HeadlessGbaLinkedSessionJoybusModeScript::default(),
        HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
    .unwrap_err();

    assert_eq!(
        run_error.message(),
        "app-headless cannot combine --game-boy-player-joybus-bootstrap-console for GBA console 0 with explicit program media for that console"
    );
}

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

            assert_eq!(run_outcome.machine_load_report_count(), 3);
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(0).unwrap().boot_path()), "Bios");
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(1).unwrap().boot_path()), "SkipBios");
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(2).unwrap().boot_path()), "Multiboot");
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

            assert_eq!(run_outcome.machine_load_report_count(), 3);
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(0).unwrap().boot_path()), "Bios");
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(1).unwrap().boot_path()), "SkipBios");
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(2).unwrap().boot_path()), "Multiboot");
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
                    GbaGameBoyPlayerJoybusCommand::Transfer,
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

            assert_eq!(run_outcome.machine_load_report_count(), 1);
            assert!(run_outcome.machine_load_report(0).is_none());
            assert!(run_outcome.machine_load_report(1).is_none());
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(2).unwrap().boot_path()), "Multiboot");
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

            assert_eq!(run_outcome.machine_load_report_count(), 3);
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(0).unwrap().boot_path()), "Bios");
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(1).unwrap().boot_path()), "SkipBios");
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(2).unwrap().boot_path()), "Multiboot");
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
fn run_gba_linked_session_with_driver_and_input_script_applies_updates_once_per_successful_step() {
    let session_id = SessionId(97);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
    let input_script = HeadlessGbaLinkedSessionInputScript::default()
        .with_pressed_keys_step(0, 0, 0x0001)
        .unwrap()
        .with_pressed_keys_step(0, 1, 0x0000)
        .unwrap();

    driver
        .linked_session_mut()
        .machine_mut(0)
        .unwrap()
        .write_key_control(0x4000 | 0x0001)
        .unwrap();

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
            .request()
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

            assert_eq!(run_outcome.machine_load_report_count(), 1);
            assert_eq!(format!("{:?}", run_outcome.machine_load_report(0).unwrap().boot_path()), "SkipBios");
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
            .request()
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
    assert_eq!(run_outcome.applied_joybus_host_transfer_update_count(), 1);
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
            .request()
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(
        expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[1].pending_joybus_host_command_requests()[0])
            .request()
            .pending_command()
            .joybus_status(),
        0x0038
    );
    assert_eq!(
        expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[1].pending_joybus_host_command_requests()[0])
            .request()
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
            .request()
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
fn run_outcome_exposes_pre_run_frame_publication_batches_outside_session_step_timelines() {
    let session_id = SessionId(101);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

    let step_report = driver.step(1232 * 160).unwrap();
    let run_outcome = run_gba_linked_session_with_driver(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_completed_frame_publication_count(1),
        driver,
    )
    .unwrap();

    assert!(!step_report.blocked_on_joybus_host_work());
    assert_eq!(step_report.completed_frame_publication_count(), 1);
    assert_eq!(run_outcome.session_step_count(), 0);
    assert_eq!(
        run_outcome
            .pre_run_completed_frame_publication_batch_reports()
            .len(),
        1
    );
    assert_eq!(run_outcome.pre_run_completed_frame_publication_batch_reports()[0].session_step_index(), None);
    assert_eq!(
        run_outcome.pre_run_completed_frame_publication_batch_reports()[0].completed_frame_publication_count(),
        1
    );
    assert!(run_outcome.session_step_timeline_views().is_empty());
}

#[test]
fn session_step_timeline_views_group_owner_reports_by_session_step() {
    let session_id = SessionId(102);
    let input_script = HeadlessGbaLinkedSessionInputScript::default()
        .with_pressed_keys_step(0, 0, 0x0001)
        .unwrap();
    let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
        .with_joybus_mode_step(0, 0, 0x0040, 0x0030)
        .unwrap();
    let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
        .with_joybus_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Poll)
        .unwrap();

    let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
        .with_joybus_host_transfer_step(0, 0, 0x0040, 0x0030, 0x1122_3344)
        .unwrap();

    let run_outcome = run_gba_linked_session_with_owner_configuration(
        HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(session_id),
        input_script,
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
    )
    .unwrap();
    let session_step_timeline_views = run_outcome.session_step_timeline_views();

    assert!(
        run_outcome
            .pre_run_completed_frame_publication_batch_reports()
            .is_empty()
    );
    assert_eq!(session_step_timeline_views.len(), 1);
    assert_eq!(session_step_timeline_views[0].session_step_index(), 0);
    assert_eq!(
        session_step_timeline_views[0].applied_input_updates(),
        &[HeadlessGbaLinkedSessionAppliedInputUpdate::new(
            0, 0, 0x0001, false
        )]
    );
    assert_eq!(
        session_step_timeline_views[0].applied_joybus_mode_updates(),
        &[game_boy_player_applied_joybus_mode_update(0, 0, 0x0040, 0x0030)]
    );
    assert_eq!(
        session_step_timeline_views[0].applied_joybus_host_transfer_updates(),
        &[game_boy_player_applied_joybus_host_transfer_update(
            0,
            0,
            0x0040,
            0x0030,
            0x1122_3344
        )]
    );
    assert_eq!(
        session_step_timeline_views[0].applied_joybus_packet_updates(),
        &[game_boy_player_applied_joybus_packet_update(
            0,
            0,
            GbaGameBoyPlayerJoybusCommand::Poll,
            GbaGameBoyPlayerJoybusResponse::Status { status: 0x38 },
        )]
    );
    assert_eq!(
        session_step_timeline_views[0]
            .blocked_joybus_host_work_reports()
            .len(),
        1
    );
    assert_eq!(session_step_timeline_views[0].blocked_joybus_host_work_reports()[0].session_step_index(), 0);
    assert_eq!(
        expect_game_boy_player_blocked_request(session_step_timeline_views[0].blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0],)
            .request()
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(
        session_step_timeline_views[0].blocked_joybus_host_work_reports()[0]
            .serviced_joybus_commands()
            .len(),
        1
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(session_step_timeline_views[0].blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0],).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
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
        1
    );
}

#[test]
fn detailed_report_entry_views_flatten_pre_run_and_session_step_reports_in_formatter_order() {
    let session_id = SessionId(103);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
    let input_script = HeadlessGbaLinkedSessionInputScript::default()
        .with_pressed_keys_step(0, 0, 0x0001)
        .unwrap();
    let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
        .with_joybus_mode_step(0, 0, 0x0040, 0x0030)
        .unwrap();
    let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
        .with_joybus_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Poll)
        .unwrap();

    let pre_run_step_report = driver.step(1232 * 160).unwrap();
    let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
        .with_joybus_host_transfer_step(0, 0, 0x0040, 0x0030, 0x1122_3344)
        .unwrap();

    let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_completed_frame_publication_count(2),
        driver,
        input_script,
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
    )
    .unwrap();
    let detailed_report_entry_views = run_outcome.detailed_report_entry_views();
    let detailed_report_entry_summary = detailed_report_entry_views
        .iter()
        .map(|detailed_report_entry_view| match detailed_report_entry_view {
            HeadlessGbaLinkedSessionDetailedReportEntryView::MachineLoadReport { console_index, .. } => format!("load:{console_index}"),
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
            HeadlessGbaLinkedSessionDetailedReportEntryView::CompletedFramePublicationBatchReport(completed_frame_publication_batch_report) => format!(
                "frame:{:?}:{}",
                completed_frame_publication_batch_report.session_step_index(),
                completed_frame_publication_batch_report.completed_frame_publication_count()
            ),
        })
        .collect::<Vec<_>>();

    assert!(!pre_run_step_report.blocked_on_joybus_host_work());
    assert_eq!(pre_run_step_report.completed_frame_publication_count(), 1);
    assert_eq!(detailed_report_entry_views.len(), 7);
    assert_eq!(
        detailed_report_entry_summary,
        vec![
            "frame:None:1",
            "input:0:0",
            "mode:0:0",
            "host:0:0",
            "packet:0:0",
            "blocked:0:1",
            "frame:Some(1):1",
        ]
    );
}

fn create_temporary_media_directory(test_name: &str) -> PathBuf {
    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temporary_directory = std::env::temp_dir().join(format!("dolrus-app-headless-runner-{test_name}-{}-{unique_suffix}", std::process::id()));

    if temporary_directory.exists() {
        fs::remove_dir_all(&temporary_directory).unwrap();
    }
    fs::create_dir_all(&temporary_directory).unwrap();

    temporary_directory
}

fn expect_game_boy_player_blocked_request(
    blocked_request: HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest
) -> HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest {
    match blocked_request {
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => blocked_request,
    }
}

fn expect_game_boy_player_serviced_command(
    serviced_command: HeadlessGbaLinkedSessionServicedJoybusCommand
) -> HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand {
    match serviced_command {
        HeadlessGbaLinkedSessionServicedJoybusCommand::GameBoyPlayer(serviced_command) => serviced_command,
    }
}

trait HeadlessGbaLinkedSessionJoybusPacketScriptTestExt {
    fn with_joybus_packet_step(
        self,
        console_index: usize,
        session_step_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<Self, DolrusError>
    where
        Self: Sized;
}

impl HeadlessGbaLinkedSessionJoybusPacketScriptTestExt for HeadlessGbaLinkedSessionJoybusPacketScript {
    fn with_joybus_packet_step(
        self,
        console_index: usize,
        session_step_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<Self, DolrusError> {
        self.with_packet_step(game_boy_player_packet_step(console_index, session_step_index, command))
    }
}

trait HeadlessGbaLinkedSessionJoybusModeScriptTestExt {
    fn with_joybus_mode_step(
        self,
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> Result<Self, DolrusError>
    where
        Self: Sized;
}

impl HeadlessGbaLinkedSessionJoybusModeScriptTestExt for HeadlessGbaLinkedSessionJoybusModeScript {
    fn with_joybus_mode_step(
        self,
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> Result<Self, DolrusError> {
        self.with_mode_step(game_boy_player_mode_step(console_index, session_step_index, joybus_control, joybus_status))
    }
}

trait HeadlessGbaLinkedSessionJoybusHostTransferScriptTestExt {
    fn with_joybus_host_transfer_step(
        self,
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> Result<Self, DolrusError>
    where
        Self: Sized;
}

impl HeadlessGbaLinkedSessionJoybusHostTransferScriptTestExt for HeadlessGbaLinkedSessionJoybusHostTransferScript {
    fn with_joybus_host_transfer_step(
        self,
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> Result<Self, DolrusError> {
        self.with_host_transfer_step(game_boy_player_host_transfer_step(
            console_index,
            session_step_index,
            joybus_control,
            joybus_status,
            joybus_transmit_data,
        ))
    }
}

fn game_boy_player_packet_step(
    console_index: usize,
    session_step_index: usize,
    command: GbaGameBoyPlayerJoybusCommand,
) -> HeadlessGbaLinkedSessionJoybusPacketStep {
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(console_index, session_step_index, command).into()
}

fn game_boy_player_mode_step(
    console_index: usize,
    session_step_index: usize,
    joybus_control: u16,
    joybus_status: u16,
) -> HeadlessGbaLinkedSessionJoybusModeStep {
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep::new(console_index, session_step_index, joybus_control, joybus_status).into()
}

fn game_boy_player_host_transfer_step(
    console_index: usize,
    session_step_index: usize,
    joybus_control: u16,
    joybus_status: u16,
    joybus_transmit_data: u32,
) -> HeadlessGbaLinkedSessionJoybusHostTransferStep {
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep::new(console_index, session_step_index, joybus_control, joybus_status, joybus_transmit_data)
        .into()
}

fn game_boy_player_bootstrap_target(
    console_index: usize
) -> crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrapTarget {
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget::new(console_index).into()
}

fn game_boy_player_applied_joybus_packet_update(
    session_step_index: usize,
    console_index: usize,
    command: GbaGameBoyPlayerJoybusCommand,
    response: GbaGameBoyPlayerJoybusResponse,
) -> HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate {
    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate::new(session_step_index, console_index, command, response).into()
}

fn game_boy_player_applied_joybus_mode_update(
    session_step_index: usize,
    console_index: usize,
    joybus_control: u16,
    joybus_status: u16,
) -> HeadlessGbaLinkedSessionAppliedJoybusModeUpdate {
    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate::new(session_step_index, console_index, joybus_control, joybus_status).into()
}

fn game_boy_player_applied_joybus_host_transfer_update(
    session_step_index: usize,
    console_index: usize,
    joybus_control: u16,
    joybus_status: u16,
    joybus_transmit_data: u32,
) -> HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate {
    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate::new(
        session_step_index,
        console_index,
        joybus_control,
        joybus_status,
        joybus_transmit_data,
    )
    .into()
}
