use std::fs;

use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_gba_loader::GbaProgramLoadRequest;
use emulation_session_types::SessionId;

use super::super::{
    HeadlessGbaLinkedSessionProgramMediaProvenance, HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_driver_on_emulation_thread,
    run_gba_linked_session_program_load_requests_on_emulation_thread,
    run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration,
    run_gba_linked_session_program_load_requests_with_owner_configuration,
};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_program_load_files::{HeadlessGbaLinkedSessionProgramLoadFiles, HeadlessOwnedGbaProgramLoadRequest};
use crate::headless_gba_test_media::{
    build_branch_to_self_multiboot_payload, build_branch_to_self_test_bios, build_pending_joybus_host_transfer_multiboot_payload,
    build_pending_joybus_host_transfer_sequence_multiboot_payload, build_test_cartridge_rom,
};

use super::test_support::{
    HeadlessGbaLinkedSessionJoybusPacketScriptTestExt, create_temporary_media_directory, expect_game_boy_player_blocked_request,
    expect_game_boy_player_serviced_command, game_boy_player_applied_joybus_packet_update, game_boy_player_bootstrap_target,
};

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
            assert_eq!(run_outcome.initial_machine_load_report_count(), 2);
            assert_eq!(run_outcome.applied_input_update_count(), 0);
            assert_eq!(run_outcome.applied_joybus_packet_update_count(), 0);
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(0).unwrap().boot_path()), "Bios");
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(1).unwrap().boot_path()), "Multiboot");
            assert_eq!(
                run_outcome.final_machine_media_views()[0].machine_media_provenance(),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::DriverProvided)
            );
            assert_eq!(
                run_outcome.final_machine_media_views()[1].machine_media_provenance(),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::DriverProvided)
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(0)
                    .unwrap()
                    .firmware_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(1)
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

            assert_eq!(run_outcome.initial_machine_load_report_count(), 3);
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(0).unwrap().boot_path()), "Bios");
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(1).unwrap().boot_path()), "SkipBios");
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(2).unwrap().boot_path()), "Multiboot");
            assert_eq!(
                run_outcome.final_machine_media_views()[0].machine_media_provenance(),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
            );
            assert_eq!(
                run_outcome.final_machine_media_views()[1].machine_media_provenance(),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
            );
            assert_eq!(
                run_outcome.final_machine_media_views()[2].machine_media_provenance(),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(0)
                    .unwrap()
                    .firmware_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(0)
                    .unwrap()
                    .cartridge_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(1)
                    .unwrap()
                    .firmware_metadata()
                    .is_none()
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(1)
                    .unwrap()
                    .cartridge_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(2)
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
fn run_gba_linked_session_program_load_requests_can_wait_until_media_surfaces_pending_joybus_host_work() {
    let session_id = SessionId(118);
    let run_outcome = run_gba_linked_session_program_load_requests_on_emulation_thread(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_pending_joybus_host_work_wait(),
        vec![Some(
            HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(build_pending_joybus_host_transfer_multiboot_payload(0x1122_3344)),
        )],
    )
    .unwrap();

    assert_eq!(run_outcome.initial_machine_load_report_count(), 1);
    assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(0).unwrap().boot_path()), "Multiboot");
    assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_request_count(), 1);
    assert_eq!(
        expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
            .pending_command()
            .joybus_transmit_data(),
        0x1122_3344
    );
    assert_eq!(
        run_outcome.blocked_joybus_host_work_reports()[0]
            .serviced_joybus_commands()
            .len(),
        1
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(run_outcome.blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
    );
    assert_eq!(run_outcome.session_step_count(), 1);
}

#[test]
fn run_gba_linked_session_program_load_requests_can_wait_for_multiple_pending_joybus_host_work_batches() {
    let session_id = SessionId(119);
    let run_outcome = run_gba_linked_session_program_load_requests_on_emulation_thread(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_pending_joybus_host_work_batch_count(2),
        vec![Some(
            HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(build_pending_joybus_host_transfer_sequence_multiboot_payload(&[
                0x1122_3344,
                0x5566_7788,
            ])),
        )],
    )
    .unwrap();

    assert_eq!(run_outcome.initial_machine_load_report_count(), 1);
    assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(0).unwrap().boot_path()), "Multiboot");
    assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 2);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports()[1].session_step_index(), 1);
    assert_eq!(
        expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
            .pending_command()
            .joybus_transmit_data(),
        0x1122_3344
    );
    assert_eq!(
        expect_game_boy_player_blocked_request(run_outcome.blocked_joybus_host_work_reports()[1].pending_joybus_host_command_requests()[0])
            .pending_command()
            .joybus_transmit_data(),
        0x5566_7788
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(run_outcome.blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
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

            assert_eq!(run_outcome.initial_machine_load_report_count(), 3);
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(0).unwrap().boot_path()), "Bios");
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(1).unwrap().boot_path()), "SkipBios");
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(2).unwrap().boot_path()), "Multiboot");
            assert_eq!(
                run_outcome.final_machine_media_views()[0].machine_media_provenance(),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
            );
            assert_eq!(
                run_outcome.final_machine_media_views()[1].machine_media_provenance(),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
            );
            assert_eq!(
                run_outcome.final_machine_media_views()[2].machine_media_provenance(),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::SynthesizedGameBoyPlayerJoybusBootstrap)
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(0)
                    .unwrap()
                    .firmware_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(0)
                    .unwrap()
                    .cartridge_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(1)
                    .unwrap()
                    .firmware_metadata()
                    .is_none()
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(1)
                    .unwrap()
                    .cartridge_metadata()
                    .is_some()
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(2)
                    .unwrap()
                    .firmware_metadata()
                    .is_none()
            );
            assert!(
                run_outcome
                    .initial_machine_load_report(2)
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
            assert_eq!(run_outcome.initial_machine_load_report_count(), 1);
            assert_eq!(format!("{:?}", run_outcome.initial_machine_load_report(2).unwrap().boot_path()), "Multiboot");
            assert!(run_outcome.initial_machine_load_report(0).is_none());
            assert!(run_outcome.initial_machine_load_report(1).is_none());
            assert_eq!(run_outcome.final_machine_media_views()[0].machine_media_provenance(), None);
            assert_eq!(run_outcome.final_machine_media_views()[1].machine_media_provenance(), None);
            assert_eq!(
                run_outcome.final_machine_media_views()[2].machine_media_provenance(),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::SynthesizedGameBoyPlayerJoybusBootstrap)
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
