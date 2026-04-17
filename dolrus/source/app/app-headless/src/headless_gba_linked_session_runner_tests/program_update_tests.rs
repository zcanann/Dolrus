use std::fs;

use emulation_gba_loader::GbaProgramLoadRequest;
use emulation_gba_machine::GbaMachineBootPath;
use emulation_session_types::SessionId;

use super::super::{
    HeadlessGbaLinkedSessionAppliedProgramUpdate, HeadlessGbaLinkedSessionProgramMediaProvenance, HeadlessGbaLinkedSessionRunConfiguration,
    run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates,
};
use super::test_support::create_temporary_media_directory;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
    HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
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
use crate::headless_gba_test_media::{
    build_boktai_test_cartridge_rom, build_e_reader_test_cartridge_rom, build_gyro_test_cartridge_rom, build_test_cartridge_rom, build_tilt_test_cartridge_rom,
};

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_loads_media_before_stepping() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-load-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(112);
            let driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramLoadStep::new(
                        0,
                        0,
                        HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(vec![0x01, 0x02, 0x03, 0x04]),
                    )
                    .into(),
                )
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            assert_eq!(run_outcome.applied_program_update_count(), 1);
            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(applied_program_load_update) => {
                    assert_eq!(applied_program_load_update.session_step_index(), 0);
                    assert_eq!(applied_program_load_update.console_index(), 0);
                    assert!(
                        applied_program_load_update
                            .replaced_machine_load_report()
                            .is_none()
                    );
                    assert_eq!(applied_program_load_update.replaced_machine_media_provenance(), None);
                    assert_eq!(applied_program_load_update.replaced_cartridge_rom_source_path(), None);
                    assert_eq!(applied_program_load_update.replaced_machine_cartridge_hardware_snapshot(), None);
                    assert_eq!(applied_program_load_update.machine_load_report().boot_path(), GbaMachineBootPath::Multiboot);
                    assert_eq!(
                        applied_program_load_update.machine_media_provenance(),
                        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided
                    );
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected a program load update")
                }
            }
            assert_eq!(run_outcome.initial_machine_load_report_count(), 0);
            assert!(run_outcome.initial_machine_load_report(0).is_none());
            assert_eq!(
                run_outcome.final_machine_media_views()[0].machine_media_provenance(),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
            );
            assert_eq!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::Multiboot
            );
            assert_eq!(run_outcome.session_step_count(), 1);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_applies_clear_steps_after_earlier_blocked_host_work() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-clear-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(113);
            let multiboot_payload_bytes = [0x01, 0x02, 0x03, 0x04];
            let mut driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(
                session_id,
                &[GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramClearStep::new(0, 1).into())
                .unwrap();

            driver
                .prime_game_boy_player_joybus_host_transfer_request(0, 0x0000, 0x0000, 0x1122_3344)
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(2)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            assert_eq!(run_outcome.applied_program_update_count(), 1);
            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(applied_program_clear_update) => {
                    assert_eq!(applied_program_clear_update.session_step_index(), 1);
                    assert_eq!(applied_program_clear_update.console_index(), 0);
                    assert_eq!(
                        applied_program_clear_update
                            .cleared_machine_load_report()
                            .unwrap()
                            .boot_path(),
                        GbaMachineBootPath::Multiboot
                    );
                    assert_eq!(
                        applied_program_clear_update.cleared_machine_media_provenance(),
                        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::DriverProvided)
                    );
                    assert!(
                        applied_program_clear_update
                            .machine_load_report_after_clear()
                            .is_none()
                    );
                    assert_eq!(applied_program_clear_update.machine_media_provenance_after_clear(), None);
                    assert_eq!(applied_program_clear_update.cartridge_rom_source_path_after_clear(), None);
                    assert_eq!(applied_program_clear_update.machine_cartridge_hardware_snapshot_after_clear(), None);
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(_) => {
                    panic!("expected a program clear update")
                }
            }
            assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
            assert_eq!(run_outcome.session_step_count(), 2);
            assert_eq!(run_outcome.initial_machine_load_report_count(), 1);
            assert_eq!(run_outcome.initial_machine_load_report(0).unwrap().boot_path(), GbaMachineBootPath::Multiboot);
            assert_eq!(run_outcome.final_machine_media_views()[0].machine_media_provenance(), None);
            assert!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .is_none()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_captures_step_writebacks_before_same_step_program_replacement() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-step-writeback-before-replacement-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(116);
            let mut initial_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
            let mut initial_cartridge_save_bytes = vec![0xFF; 0x0000_8000];
            let mut replacement_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
            initial_cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
            replacement_cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
            initial_cartridge_save_bytes[0x1234] = 0x5A;
            initial_cartridge_save_bytes[0x7FFF] = 0xC3;

            let driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                1,
                &[Some(
                    HeadlessOwnedGbaProgramLoadRequest::new()
                        .with_cartridge_rom_bytes(initial_cartridge_rom_bytes)
                        .with_cartridge_save_bytes(initial_cartridge_save_bytes.clone()),
                )],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramLoadStep::new(
                        0,
                        0,
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(replacement_cartridge_rom_bytes),
                    )
                    .into(),
                )
                .unwrap();
            let writeback_script = HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
                .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 0, "C:/captures/before-replace.sav"))
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                writeback_script,
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            assert_eq!(run_outcome.captured_cartridge_save_writebacks().len(), 1);
            let captured_writeback = &run_outcome.captured_cartridge_save_writebacks()[0];
            assert_eq!(captured_writeback.console_index(), 0);
            assert_eq!(captured_writeback.session_step_index(), 0);
            assert_eq!(captured_writeback.output_file_path(), "C:/captures/before-replace.sav");
            assert_eq!(captured_writeback.save_bytes(), initial_cartridge_save_bytes);
            assert_eq!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::SkipBios
            );
            assert_eq!(run_outcome.cartridge_save_bytes(0).unwrap(), vec![0xFF; 0x0000_8000]);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_preserves_initial_load_reports_when_program_updates_replace_media() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-update-initial-load-report-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let temporary_directory = create_temporary_media_directory("runner-program-update-initial-load-report");
            let initial_cartridge_rom_file_path = temporary_directory.join("initial.gba");
            let replacement_cartridge_rom_file_path = temporary_directory.join("replacement.gba");
            let initial_cartridge_rom_source_path = initial_cartridge_rom_file_path.display().to_string();
            let replacement_cartridge_rom_source_path = replacement_cartridge_rom_file_path.display().to_string();

            fs::write(&initial_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
            fs::write(&replacement_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();

            let session_id = SessionId(115);
            let driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                1,
                &[Some(
                    HeadlessOwnedGbaProgramLoadRequest::new()
                        .with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))
                        .with_cartridge_rom_source_path(initial_cartridge_rom_source_path.clone()),
                )],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramLoadStep::new(
                        0,
                        0,
                        HeadlessOwnedGbaProgramLoadRequest::new()
                            .with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))
                            .with_cartridge_rom_source_path(replacement_cartridge_rom_source_path.clone()),
                    )
                    .into(),
                )
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            assert_eq!(run_outcome.initial_machine_load_report_count(), 1);
            assert_eq!(run_outcome.initial_machine_load_report(0).unwrap().boot_path(), GbaMachineBootPath::SkipBios);
            assert_eq!(
                run_outcome.initial_machine_media_provenance(0),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
            );
            assert_eq!(
                run_outcome.final_machine_media_views()[0].machine_media_provenance(),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
            );
            assert_eq!(
                run_outcome.initial_machine_cartridge_rom_source_path(0),
                Some(initial_cartridge_rom_source_path.as_str())
            );
            assert_eq!(
                run_outcome.final_machine_media_views()[0].cartridge_rom_source_path(),
                Some(replacement_cartridge_rom_source_path.as_str())
            );
            assert_eq!(
                run_outcome.final_machine_media_views()[0].cartridge_rom_source_path(),
                Some(replacement_cartridge_rom_source_path.as_str())
            );
            assert_eq!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::SkipBios
            );
            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(applied_program_load_update) => {
                    assert_eq!(
                        applied_program_load_update
                            .replaced_machine_load_report()
                            .unwrap()
                            .boot_path(),
                        GbaMachineBootPath::SkipBios
                    );
                    assert_eq!(
                        applied_program_load_update.replaced_machine_media_provenance(),
                        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
                    );
                    assert_eq!(
                        applied_program_load_update.replaced_cartridge_rom_source_path(),
                        Some(initial_cartridge_rom_source_path.as_str())
                    );
                    assert_eq!(
                        applied_program_load_update.cartridge_rom_source_path(),
                        Some(replacement_cartridge_rom_source_path.as_str())
                    );
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected a program load update")
                }
            }

            fs::remove_dir_all(&temporary_directory).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_preserves_program_update_cartridge_source_paths() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-load-step-source-path-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let temporary_directory = create_temporary_media_directory("runner-program-update-source-path");
            let cartridge_rom_file_path = temporary_directory.join("console-0.gba");
            let cartridge_rom_source_path = cartridge_rom_file_path.display().to_string();

            fs::write(&cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();

            let session_id = SessionId(114);
            let driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramLoadStep::new(
                        0,
                        0,
                        HeadlessOwnedGbaProgramLoadRequest::new()
                            .with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))
                            .with_cartridge_rom_source_path(cartridge_rom_source_path.clone()),
                    )
                    .into(),
                )
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(applied_program_load_update) => {
                    assert_eq!(
                        applied_program_load_update.cartridge_rom_source_path(),
                        Some(cartridge_rom_source_path.as_str())
                    );
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected a program load update")
                }
            }

            fs::remove_dir_all(&temporary_directory).unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_queues_e_reader_scan_cards_without_reloading_media() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-queue-e-reader-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(117);
            let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
            cartridge_rom_bytes[0x00AC..0x00B0].copy_from_slice(b"PSAE");
            cartridge_rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");
            let driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                1,
                &[Some(
                    HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(cartridge_rom_bytes),
                )],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, vec![vec![0x12, 0x34], vec![0x56, 0x78]]).into(),
                )
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            assert_eq!(run_outcome.applied_program_update_count(), 1);
            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(applied_program_update_cartridge_state) => {
                    assert_eq!(applied_program_update_cartridge_state.session_step_index(), 0);
                    assert_eq!(applied_program_update_cartridge_state.console_index(), 0);
                    assert!(!applied_program_update_cartridge_state.replaced_cartridge_save());
                    assert_eq!(applied_program_update_cartridge_state.queued_scan_card_count(), 2);
                    assert_eq!(
                        applied_program_update_cartridge_state
                            .machine_load_report()
                            .cartridge_metadata()
                            .unwrap()
                            .queued_e_reader_scan_card_count(),
                        2
                    );
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected an e-reader queue update")
                }
            }
            assert_eq!(
                run_outcome
                    .initial_machine_load_report(0)
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                0
            );
            assert_eq!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                2
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_accumulates_e_reader_scan_cards_across_queue_steps() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-queue-e-reader-accumulate-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(122);
            let driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                1,
                &[Some(
                    HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_e_reader_test_cartridge_rom(0x0002_0000)),
                )],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, vec![vec![0x12, 0x34]]).into())
                .unwrap()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 1, None, vec![vec![0x56, 0x78]]).into())
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(2)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            assert_eq!(run_outcome.applied_program_update_count(), 2);
            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(applied_program_update_cartridge_state) => {
                    assert_eq!(applied_program_update_cartridge_state.session_step_index(), 0);
                    assert_eq!(applied_program_update_cartridge_state.console_index(), 0);
                    assert_eq!(applied_program_update_cartridge_state.queued_scan_card_count(), 1);
                    assert_eq!(
                        applied_program_update_cartridge_state
                            .machine_load_report()
                            .cartridge_metadata()
                            .unwrap()
                            .queued_e_reader_scan_card_count(),
                        1
                    );
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected an e-reader queue update")
                }
            }
            match &run_outcome.applied_program_updates()[1] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(applied_program_update_cartridge_state) => {
                    assert_eq!(applied_program_update_cartridge_state.session_step_index(), 1);
                    assert_eq!(applied_program_update_cartridge_state.console_index(), 0);
                    assert_eq!(applied_program_update_cartridge_state.queued_scan_card_count(), 1);
                    assert_eq!(
                        applied_program_update_cartridge_state
                            .machine_load_report()
                            .cartridge_metadata()
                            .unwrap()
                            .queued_e_reader_scan_card_count(),
                        2
                    );
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected an e-reader queue update")
                }
            }
            assert_eq!(
                run_outcome
                    .initial_machine_load_report(0)
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                0
            );
            assert_eq!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .queued_e_reader_scan_card_count(),
                2
            );

            let final_hardware_snapshot = run_outcome.final_machine_media_views()[0]
                .machine_cartridge_hardware_snapshot()
                .unwrap();
            assert!(final_hardware_snapshot.provisioned_e_reader());
            assert_eq!(final_hardware_snapshot.e_reader_queued_scan_card_count(), 2);
            assert!(!final_hardware_snapshot.e_reader_scan_enabled());
            assert_eq!(final_hardware_snapshot.e_reader_scan_x(), 0);
            assert_eq!(final_hardware_snapshot.e_reader_scan_y(), 0);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_preserves_reset_scan_progress_while_queueing_a_new_card() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-queue-e-reader-reset-state-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(123);
            let driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                1,
                &[Some(
                    HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_e_reader_test_cartridge_rom(0x0002_0000)),
                )],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, vec![vec![0x12, 0x34]]).into())
                .unwrap()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 1, None, Vec::new())
                        .with_e_reader_scan_height(1)
                        .with_e_reader_scan_enabled(true)
                        .into(),
                )
                .unwrap()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 2, None, Vec::new())
                        .with_e_reader_scanline_advance()
                        .into(),
                )
                .unwrap()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 3, None, Vec::new())
                        .with_e_reader_reset()
                        .into(),
                )
                .unwrap()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 4, None, vec![vec![0x56, 0x78]]).into())
                .unwrap()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 5, None, Vec::new())
                        .with_e_reader_scan_enabled(true)
                        .into(),
                )
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(6)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            assert_eq!(run_outcome.applied_program_update_count(), 6);
            match &run_outcome.applied_program_updates()[4] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(applied_program_update_cartridge_state) => {
                    assert_eq!(applied_program_update_cartridge_state.session_step_index(), 4);
                    assert_eq!(applied_program_update_cartridge_state.console_index(), 0);
                    assert_eq!(applied_program_update_cartridge_state.queued_scan_card_count(), 1);
                    assert_eq!(
                        applied_program_update_cartridge_state
                            .machine_load_report()
                            .cartridge_metadata()
                            .unwrap()
                            .queued_e_reader_scan_card_count(),
                        1
                    );
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected an e-reader queue update")
                }
            }
            match &run_outcome.applied_program_updates()[5] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(applied_program_update_cartridge_state) => {
                    assert_eq!(applied_program_update_cartridge_state.session_step_index(), 5);
                    assert_eq!(applied_program_update_cartridge_state.e_reader_scan_enabled(), Some(true));
                    let hardware_snapshot = applied_program_update_cartridge_state
                        .machine_cartridge_hardware_snapshot()
                        .expect("expected live hardware snapshot");
                    assert!(hardware_snapshot.provisioned_e_reader());
                    assert!(hardware_snapshot.e_reader_scan_enabled());
                    assert_eq!(hardware_snapshot.e_reader_scan_x(), 0);
                    assert_eq!(hardware_snapshot.e_reader_scan_y(), 0);
                    assert!(hardware_snapshot.e_reader_current_scanline_block_loaded());
                    assert_eq!(hardware_snapshot.e_reader_activated_scan_card_count(), 2);
                    assert_eq!(hardware_snapshot.e_reader_queued_scan_card_count(), 0);
                    assert_eq!(hardware_snapshot.e_reader_active_scan_card_scanline_block_count(), 1);
                    assert_eq!(hardware_snapshot.e_reader_remaining_scanline_block_count(), 0);
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected an e-reader restart update")
                }
            }

            let final_hardware_snapshot = run_outcome.final_machine_media_views()[0]
                .machine_cartridge_hardware_snapshot()
                .unwrap();
            assert!(final_hardware_snapshot.provisioned_e_reader());
            assert!(final_hardware_snapshot.e_reader_scan_enabled());
            assert_eq!(final_hardware_snapshot.e_reader_scan_x(), 0);
            assert_eq!(final_hardware_snapshot.e_reader_scan_y(), 0);
            assert!(final_hardware_snapshot.e_reader_current_scanline_block_loaded());
            assert_eq!(final_hardware_snapshot.e_reader_activated_scan_card_count(), 2);
            assert_eq!(final_hardware_snapshot.e_reader_queued_scan_card_count(), 0);
            assert_eq!(final_hardware_snapshot.e_reader_active_scan_card_scanline_block_count(), 1);
            assert_eq!(final_hardware_snapshot.e_reader_remaining_scanline_block_count(), 0);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_reloads_save_bytes_without_reloading_media() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-save-update-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(118);
            let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
            cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
            let initial_cartridge_save_bytes = vec![0x11; 0x0000_8000];
            let replacement_cartridge_save_bytes = vec![0x22; 0x0000_8000];

            let driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                1,
                &[Some(
                    HeadlessOwnedGbaProgramLoadRequest::new()
                        .with_cartridge_rom_bytes(cartridge_rom_bytes)
                        .with_cartridge_save_bytes(initial_cartridge_save_bytes),
                )],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, Some(replacement_cartridge_save_bytes.clone()), Vec::new()).into(),
                )
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            assert_eq!(run_outcome.applied_program_update_count(), 1);
            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(applied_program_update_cartridge_state) => {
                    assert_eq!(applied_program_update_cartridge_state.session_step_index(), 0);
                    assert_eq!(applied_program_update_cartridge_state.console_index(), 0);
                    assert!(applied_program_update_cartridge_state.replaced_cartridge_save());
                    assert_eq!(applied_program_update_cartridge_state.queued_scan_card_count(), 0);
                    assert_eq!(
                        applied_program_update_cartridge_state.machine_media_provenance(),
                        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided
                    );
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected a cartridge state update")
                }
            }
            assert_eq!(run_outcome.cartridge_save_bytes(0).unwrap(), replacement_cartridge_save_bytes);
            assert_eq!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::SkipBios
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_reloads_e_reader_backed_save_bytes_without_dropping_live_scan_visibility() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-e-reader-save-update-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(123);
            let initial_cartridge_save_bytes = vec![0x11; 0x0002_0000];
            let replacement_cartridge_save_bytes = vec![0x22; 0x0002_0000];
            let mut driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                1,
                &[Some(
                    HeadlessOwnedGbaProgramLoadRequest::new()
                        .with_cartridge_rom_bytes(build_e_reader_test_cartridge_rom(0x0002_0000))
                        .with_cartridge_save_bytes(initial_cartridge_save_bytes),
                )],
            )
            .unwrap();
            driver
                .update_machine_cartridge_state(0, None, &[&[0x12, 0x34, 0x56]])
                .unwrap();
            driver
                .set_machine_cartridge_e_reader_scan_height(0, 14)
                .unwrap();
            driver
                .set_machine_cartridge_e_reader_scan_enabled(0, true)
                .unwrap();

            let initial_hardware_snapshot = driver
                .linked_session()
                .machine(0)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(initial_hardware_snapshot.provisioned_e_reader());
            assert!(initial_hardware_snapshot.e_reader_scan_enabled());
            assert_eq!(initial_hardware_snapshot.e_reader_configured_scan_height(), 14);
            assert_eq!(initial_hardware_snapshot.e_reader_activated_scan_card_count(), 1);
            assert_eq!(initial_hardware_snapshot.e_reader_queued_scan_card_count(), 0);
            assert!(initial_hardware_snapshot.e_reader_current_scanline_block_loaded());

            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, Some(replacement_cartridge_save_bytes.clone()), Vec::new()).into(),
                )
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            assert_eq!(run_outcome.applied_program_update_count(), 1);
            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(applied_program_update_cartridge_state) => {
                    assert_eq!(applied_program_update_cartridge_state.session_step_index(), 0);
                    assert_eq!(applied_program_update_cartridge_state.console_index(), 0);
                    assert!(applied_program_update_cartridge_state.replaced_cartridge_save());
                    assert_eq!(applied_program_update_cartridge_state.queued_scan_card_count(), 0);
                    assert_eq!(
                        applied_program_update_cartridge_state.machine_media_provenance(),
                        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided
                    );
                    assert!(
                        applied_program_update_cartridge_state
                            .machine_load_report()
                            .cartridge_metadata()
                            .unwrap()
                            .provisioned_e_reader()
                    );

                    let hardware_snapshot = applied_program_update_cartridge_state
                        .machine_cartridge_hardware_snapshot()
                        .expect("expected e-reader hardware snapshot");
                    assert!(hardware_snapshot.provisioned_e_reader());
                    assert!(hardware_snapshot.e_reader_scan_enabled());
                    assert_eq!(hardware_snapshot.e_reader_configured_scan_height(), 14);
                    assert_eq!(hardware_snapshot.e_reader_activated_scan_card_count(), 1);
                    assert_eq!(hardware_snapshot.e_reader_queued_scan_card_count(), 0);
                    assert!(hardware_snapshot.e_reader_current_scanline_block_loaded());
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected a cartridge state update")
                }
            }

            assert_eq!(run_outcome.cartridge_save_bytes(0).unwrap(), replacement_cartridge_save_bytes);
            let final_hardware_snapshot = run_outcome.final_machine_media_views()[0]
                .machine_cartridge_hardware_snapshot()
                .expect("expected final e-reader hardware snapshot");
            assert!(final_hardware_snapshot.provisioned_e_reader());
            assert!(final_hardware_snapshot.e_reader_scan_enabled());
            assert_eq!(final_hardware_snapshot.e_reader_configured_scan_height(), 14);
            assert_eq!(final_hardware_snapshot.e_reader_activated_scan_card_count(), 1);
            assert_eq!(final_hardware_snapshot.e_reader_queued_scan_card_count(), 0);
            assert!(final_hardware_snapshot.e_reader_current_scanline_block_loaded());
            assert_eq!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::SkipBios
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_reloads_rtc_backed_persistent_save_bytes_without_reloading_media() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-rtc-save-update-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(122);
            let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
            cartridge_rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");
            cartridge_rom_bytes[0x0120..0x0128].copy_from_slice(b"SIIRTC_V");

            let replacement_rtc_time_bytes = [0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x01];
            let replacement_cartridge_save_bytes = {
                let mut persistent_save_bytes = vec![0xFF; 0x0002_0000];
                persistent_save_bytes.extend_from_slice(&replacement_rtc_time_bytes);
                persistent_save_bytes.push(0x40);
                persistent_save_bytes.extend_from_slice(&0x0000_1234u64.to_le_bytes());
                persistent_save_bytes
            };

            let driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                1,
                &[Some(
                    HeadlessOwnedGbaProgramLoadRequest::new()
                        .with_cartridge_rom_bytes(cartridge_rom_bytes)
                        .with_cartridge_save_bytes(vec![0xFF; 0x0002_0000]),
                )],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, Some(replacement_cartridge_save_bytes.clone()), Vec::new()).into(),
                )
                .unwrap();
            let writeback_script = HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
                .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 1, "C:/captures/after-rtc-step.sav"))
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(2)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                writeback_script,
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            assert_eq!(run_outcome.applied_program_update_count(), 1);
            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(applied_program_update_cartridge_state) => {
                    assert_eq!(applied_program_update_cartridge_state.session_step_index(), 0);
                    assert_eq!(applied_program_update_cartridge_state.console_index(), 0);
                    assert!(applied_program_update_cartridge_state.replaced_cartridge_save());
                    assert_eq!(applied_program_update_cartridge_state.queued_scan_card_count(), 0);
                    assert_eq!(
                        applied_program_update_cartridge_state.machine_media_provenance(),
                        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided
                    );

                    let hardware_snapshot = applied_program_update_cartridge_state
                        .machine_cartridge_hardware_snapshot()
                        .expect("expected RTC hardware snapshot");
                    assert!(hardware_snapshot.provisioned_rtc_gpio());
                    assert_eq!(hardware_snapshot.rtc_control(), Some(0x40));
                    assert_eq!(hardware_snapshot.rtc_time_bytes(), Some(replacement_rtc_time_bytes));
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected a cartridge state update")
                }
            }

            assert_eq!(run_outcome.captured_cartridge_save_writebacks().len(), 1);
            let captured_writeback = &run_outcome.captured_cartridge_save_writebacks()[0];
            assert_eq!(captured_writeback.console_index(), 0);
            assert_eq!(captured_writeback.session_step_index(), 1);
            assert_eq!(captured_writeback.output_file_path(), "C:/captures/after-rtc-step.sav");
            assert_eq!(captured_writeback.save_bytes(), replacement_cartridge_save_bytes);
            let captured_hardware_snapshot = captured_writeback
                .machine_media_snapshot()
                .machine_cartridge_hardware_snapshot()
                .expect("expected captured RTC hardware snapshot");
            assert!(captured_hardware_snapshot.provisioned_rtc_gpio());
            assert_eq!(captured_hardware_snapshot.rtc_control(), Some(0x40));
            assert_eq!(captured_hardware_snapshot.rtc_time_bytes(), Some(replacement_rtc_time_bytes));

            assert_eq!(run_outcome.cartridge_save_bytes(0).unwrap(), replacement_cartridge_save_bytes);
            let final_hardware_snapshot = run_outcome.final_machine_media_views()[0]
                .machine_cartridge_hardware_snapshot()
                .expect("expected final RTC hardware snapshot");
            assert!(final_hardware_snapshot.provisioned_rtc_gpio());
            assert_eq!(final_hardware_snapshot.rtc_control(), Some(0x40));
            assert_eq!(final_hardware_snapshot.rtc_time_bytes(), Some(replacement_rtc_time_bytes));
            assert_eq!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .unwrap()
                    .boot_path(),
                GbaMachineBootPath::SkipBios
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_applies_light_sensor_steps_without_reloading_media() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-light-sensor-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(119);
            let driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                1,
                &[Some(
                    HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_boktai_test_cartridge_rom(0x0002_0000)),
                )],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, Vec::new())
                        .with_light_sensor_luminance_level(3)
                        .into(),
                )
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(applied_program_update_cartridge_state) => {
                    assert_eq!(applied_program_update_cartridge_state.light_sensor_luminance_level(), Some(3));
                    assert_eq!(applied_program_update_cartridge_state.gyro_sensor_sample(), None);
                    assert_eq!(applied_program_update_cartridge_state.tilt_sensor_sample_levels(), None);
                    assert!(
                        applied_program_update_cartridge_state
                            .machine_load_report()
                            .cartridge_metadata()
                            .unwrap()
                            .provisioned_light_sensor()
                    );
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected a cartridge state update")
                }
            }
            assert_eq!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .unwrap()
                    .cartridge_metadata()
                    .unwrap()
                    .provisioned_light_sensor(),
                true
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_applies_gyro_sensor_steps_without_reloading_media() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-gyro-sensor-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(120);
            let driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                1,
                &[Some(
                    HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_gyro_test_cartridge_rom(0x0002_0000)),
                )],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, Vec::new())
                        .with_gyro_sensor_sample(0x0ABC)
                        .into(),
                )
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(applied_program_update_cartridge_state) => {
                    assert_eq!(applied_program_update_cartridge_state.light_sensor_luminance_level(), None);
                    assert_eq!(applied_program_update_cartridge_state.gyro_sensor_sample(), Some(0x0ABC));
                    assert_eq!(applied_program_update_cartridge_state.tilt_sensor_sample_levels(), None);
                    assert!(
                        applied_program_update_cartridge_state
                            .machine_load_report()
                            .cartridge_metadata()
                            .unwrap()
                            .provisioned_gyro_sensor()
                    );
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected a cartridge state update")
                }
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_applies_tilt_sensor_steps_without_reloading_media() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-tilt-sensor-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(121);
            let driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                session_id,
                1,
                &[Some(
                    HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_tilt_test_cartridge_rom(0x0002_0000)),
                )],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, Vec::new())
                        .with_tilt_sensor_sample_levels(0x0345, 0x0678)
                        .into(),
                )
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(applied_program_update_cartridge_state) => {
                    assert_eq!(applied_program_update_cartridge_state.light_sensor_luminance_level(), None);
                    assert_eq!(applied_program_update_cartridge_state.gyro_sensor_sample(), None);
                    assert_eq!(applied_program_update_cartridge_state.tilt_sensor_sample_levels(), Some((0x0345, 0x0678)));
                    assert!(
                        applied_program_update_cartridge_state
                            .machine_load_report()
                            .cartridge_metadata()
                            .unwrap()
                            .provisioned_tilt_sensor()
                    );
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) | HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => {
                    panic!("expected a cartridge state update")
                }
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
