use emulation_gba_loader::GbaProgramLoadRequest;
use emulation_session_types::SessionId;

use super::super::{
    HeadlessGbaLinkedSessionDriver, HeadlessGbaLinkedSessionRunConfiguration, HeadlessGbaLinkedSessionRunMode, run_gba_linked_session,
    run_gba_linked_session_program_load_requests, run_gba_linked_session_with_driver,
    run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates,
};
use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackScript;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_update_script::{HeadlessGbaLinkedSessionProgramClearStep, HeadlessGbaLinkedSessionProgramUpdateScript};
use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunTermination;

const GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * 160;
const GBA_DOUBLE_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * (160 + 68 + 160);

#[test]
fn run_gba_linked_session_returns_frame_details_when_publications_are_requested() {
    let run_outcome = run_gba_linked_session(HeadlessGbaLinkedSessionRunConfiguration::default()).unwrap();

    assert_eq!(run_outcome.session_id(), SessionId(0));
    assert_eq!(run_outcome.attached_console_count(), 1);
    assert_eq!(run_outcome.initial_machine_load_report_count(), 0);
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
    assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::CompletedFrameTargetReached);
}

#[test]
fn run_gba_linked_session_allows_zero_publication_targets_without_frame_details() {
    let run_outcome = run_gba_linked_session(HeadlessGbaLinkedSessionRunConfiguration::default().with_target_completed_frame_publication_count(0)).unwrap();

    assert_eq!(run_outcome.session_id(), SessionId(0));
    assert_eq!(run_outcome.attached_console_count(), 1);
    assert_eq!(run_outcome.initial_machine_load_report_count(), 0);
    assert_eq!(run_outcome.applied_input_update_count(), 0);
    assert_eq!(run_outcome.applied_joybus_packet_update_count(), 0);
    assert_eq!(run_outcome.completed_frame_publication_count(), 0);
    assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
    assert_eq!(run_outcome.session_step_count(), 0);
    assert_eq!(run_outcome.first_frame_index(), None);
    assert_eq!(run_outcome.last_frame_index(), None);
    assert_eq!(run_outcome.first_frame_captured_scanline_count(), None);
    assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::CompletedFrameTargetReached);
}

#[test]
fn run_gba_linked_session_respects_fixed_step_batch_mode() {
    let run_outcome = run_gba_linked_session(HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(2)).unwrap();

    assert_eq!(run_outcome.session_id(), SessionId(0));
    assert_eq!(run_outcome.attached_console_count(), 1);
    assert_eq!(run_outcome.initial_machine_load_report_count(), 0);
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
    assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached);
}

#[test]
fn run_gba_linked_session_can_stop_at_a_maximum_session_step_limit_before_reaching_the_frame_target() {
    let run_outcome = run_gba_linked_session(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_target_completed_frame_publication_count(2)
            .with_max_session_step_count(1),
    )
    .unwrap();

    assert_eq!(run_outcome.completed_frame_publication_count(), 1);
    assert_eq!(run_outcome.session_step_count(), 1);
    assert_eq!(run_outcome.first_frame_index(), Some(0));
    assert_eq!(run_outcome.last_frame_index(), Some(0));
    assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached);
}

#[test]
fn run_gba_linked_session_completed_frame_targets_count_multiple_frame_handoffs_from_one_coarse_step() {
    let run_outcome = run_gba_linked_session_program_load_requests(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_elapsed_cycles_per_step(GBA_DOUBLE_FRAME_HANDOFF_CYCLE_COUNT)
            .with_target_completed_frame_publication_count(2)
            .with_max_session_step_count(1),
        vec![Some(
            HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(build_unblanked_backdrop_multiboot_payload()),
        )],
    )
    .unwrap();

    assert_eq!(run_outcome.completed_frame_publication_count(), 2);
    assert_eq!(run_outcome.session_step_count(), 1);
    assert_eq!(run_outcome.first_frame_index(), Some(0));
    assert_eq!(run_outcome.last_frame_index(), Some(1));
    assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::CompletedFrameTargetReached);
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
fn run_gba_linked_session_visible_frame_targets_wait_for_loaded_unblanked_output() {
    let run_outcome = run_gba_linked_session_program_load_requests(
        HeadlessGbaLinkedSessionRunConfiguration::default().with_target_visible_frame_publication_count(1),
        vec![Some(
            HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(build_unblanked_backdrop_multiboot_payload()),
        )],
    )
    .unwrap();

    assert_eq!(run_outcome.completed_frame_publication_count(), 1);
    assert_eq!(run_outcome.session_step_count(), 1);
    assert_eq!(run_outcome.first_frame_index(), Some(0));
    assert_eq!(run_outcome.last_frame_index(), Some(0));
    assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::VisibleFrameTargetReached);
    assert!(
        !run_outcome.final_machine_media_views()[0]
            .machine_display_state()
            .unwrap()
            .forced_blank()
    );
}

#[test]
fn run_gba_linked_session_visible_frame_targets_do_not_treat_every_raw_handoff_from_one_coarse_step_as_visible_output() {
    let run_outcome = run_gba_linked_session_program_load_requests(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_elapsed_cycles_per_step(GBA_DOUBLE_FRAME_HANDOFF_CYCLE_COUNT)
            .with_target_visible_frame_publication_count(2)
            .with_max_session_step_count(1),
        vec![Some(
            HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(build_unblanked_backdrop_multiboot_payload()),
        )],
    )
    .unwrap();

    assert_eq!(run_outcome.completed_frame_publication_count(), 2);
    assert_eq!(run_outcome.session_step_count(), 1);
    assert_eq!(run_outcome.first_frame_index(), Some(0));
    assert_eq!(run_outcome.last_frame_index(), Some(1));
    assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached);
}

#[test]
fn run_gba_linked_session_visible_frame_targets_ignore_blank_probe_publications() {
    let run_outcome = run_gba_linked_session(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_target_visible_frame_publication_count(1)
            .with_max_session_step_count(1),
    )
    .unwrap();

    assert_eq!(run_outcome.completed_frame_publication_count(), 0);
    assert!(
        run_outcome
            .completed_frame_publication_batch_reports()
            .is_empty()
    );
    assert_eq!(run_outcome.session_step_count(), 1);
    assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached);
}

#[test]
fn run_gba_linked_session_visible_frame_targets_ignore_unblanked_startup_white_publications() {
    let run_outcome = run_gba_linked_session_program_load_requests(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_target_visible_frame_publication_count(1)
            .with_max_session_step_count(1),
        vec![Some(
            HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(build_unblanked_white_backdrop_multiboot_payload()),
        )],
    )
    .unwrap();

    assert_eq!(run_outcome.completed_frame_publication_count(), 0);
    assert!(
        run_outcome
            .completed_frame_publication_batch_reports()
            .is_empty()
    );
    assert_eq!(run_outcome.session_step_count(), 1);
    assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached);
    assert!(
        !run_outcome.final_machine_media_views()[0]
            .machine_display_state()
            .unwrap()
            .forced_blank()
    );
}

#[test]
fn run_gba_linked_session_visible_frame_targets_ignore_pre_run_unblanked_startup_white_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-initial-white-visible-frame-target-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(48);
            let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_target_visible_frame_publication_count(1)
                .with_max_session_step_count(0);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
            let multiboot_payload_bytes = build_unblanked_white_backdrop_multiboot_payload();
            driver
                .load_machine_program(0, GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes))
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);
            assert!(
                !driver
                    .linked_session()
                    .machine(0)
                    .unwrap()
                    .display_state()
                    .unwrap()
                    .forced_blank()
            );

            let run_outcome = run_gba_linked_session_with_driver(configuration, driver).unwrap();

            assert_eq!(run_outcome.completed_frame_publication_count(), 0);
            assert!(
                run_outcome
                    .pre_run_completed_frame_publication_batch_reports()
                    .is_empty()
            );
            assert_eq!(run_outcome.session_step_count(), 0);
            assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_visible_frame_targets_count_pre_run_visible_publications() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-initial-visible-frame-target-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(41);
            let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_target_visible_frame_publication_count(1)
                .with_max_session_step_count(0);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
            let multiboot_payload_bytes = build_unblanked_backdrop_multiboot_payload();
            driver
                .load_machine_program(0, GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes))
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);
            assert!(
                !driver
                    .linked_session()
                    .machine(0)
                    .unwrap()
                    .display_state()
                    .unwrap()
                    .forced_blank()
            );

            let run_outcome = run_gba_linked_session_with_driver(configuration, driver).unwrap();

            assert_eq!(run_outcome.completed_frame_publication_count(), 1);
            assert_eq!(run_outcome.completed_frame_publication_batch_reports().len(), 1);
            assert_eq!(run_outcome.completed_frame_publication_batch_reports()[0].session_step_index(), None);
            assert_eq!(run_outcome.session_step_count(), 0);
            assert_eq!(run_outcome.first_frame_index(), Some(0));
            assert_eq!(run_outcome.last_frame_index(), Some(0));
            assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::VisibleFrameTargetReached);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_completed_frame_targets_ignore_pre_run_publications_invalidated_by_step_zero_program_updates() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-step-zero-program-update-completed-frame-target-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(42);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
            let multiboot_payload_bytes = build_unblanked_backdrop_multiboot_payload();
            driver
                .load_machine_program(0, GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes))
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramClearStep::new(0, 0).into())
                .unwrap();
            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_completed_frame_publication_count(1)
                    .with_max_session_step_count(1),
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
            assert!(
                run_outcome
                    .pre_run_completed_frame_publication_batch_reports()
                    .is_empty()
            );
            assert_eq!(run_outcome.completed_frame_publication_batch_reports().len(), 1);
            assert_eq!(run_outcome.completed_frame_publication_batch_reports()[0].session_step_index(), Some(0));
            assert_eq!(run_outcome.session_step_count(), 1);
            assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::CompletedFrameTargetReached);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_visible_frame_targets_ignore_pre_run_publications_invalidated_by_step_zero_program_updates() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-step-zero-program-update-visible-frame-target-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(43);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
            let multiboot_payload_bytes = build_unblanked_backdrop_multiboot_payload();
            driver
                .load_machine_program(0, GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes))
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);
            assert!(
                !driver
                    .linked_session()
                    .machine(0)
                    .unwrap()
                    .display_state()
                    .unwrap()
                    .forced_blank()
            );

            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramClearStep::new(0, 0).into())
                .unwrap();
            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_visible_frame_publication_count(1)
                    .with_max_session_step_count(1),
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
            assert!(
                run_outcome
                    .pre_run_completed_frame_publication_batch_reports()
                    .is_empty()
            );
            assert!(
                run_outcome
                    .completed_frame_publication_batch_reports()
                    .is_empty()
            );
            assert_eq!(run_outcome.completed_frame_publication_count(), 0);
            assert_eq!(run_outcome.session_step_count(), 1);
            assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_fixed_step_targets_apply_step_zero_program_updates_even_when_target_is_zero() {
    let session_id = SessionId(44);
    let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
    let multiboot_payload_bytes = build_unblanked_backdrop_multiboot_payload();
    driver
        .load_machine_program(0, GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes))
        .unwrap();

    let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
        .with_program_update_step(HeadlessGbaLinkedSessionProgramClearStep::new(0, 0).into())
        .unwrap();
    let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(0),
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
    assert_eq!(run_outcome.session_step_count(), 0);
    assert!(
        run_outcome.final_machine_media_views()[0]
            .machine_load_report()
            .is_none()
    );
    assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached);
}

#[test]
fn run_gba_linked_session_completed_frame_targets_apply_step_zero_program_updates_even_when_target_is_zero() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-step-zero-program-update-zero-completed-frame-target-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(47);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
            let multiboot_payload_bytes = build_unblanked_backdrop_multiboot_payload();
            driver
                .load_machine_program(0, GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes))
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramClearStep::new(0, 0).into())
                .unwrap();
            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_completed_frame_publication_count(0),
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
            assert!(
                run_outcome
                    .pre_run_completed_frame_publication_batch_reports()
                    .is_empty()
            );
            assert_eq!(run_outcome.completed_frame_publication_count(), 0);
            assert_eq!(run_outcome.session_step_count(), 0);
            assert!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .is_none()
            );
            assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::CompletedFrameTargetReached);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_visible_frame_targets_apply_step_zero_program_updates_even_when_target_is_zero() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-step-zero-program-update-zero-visible-frame-target-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(45);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
            let multiboot_payload_bytes = build_unblanked_backdrop_multiboot_payload();
            driver
                .load_machine_program(0, GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes))
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramClearStep::new(0, 0).into())
                .unwrap();
            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_visible_frame_publication_count(0),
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
            assert!(
                run_outcome
                    .pre_run_completed_frame_publication_batch_reports()
                    .is_empty()
            );
            assert_eq!(run_outcome.completed_frame_publication_count(), 0);
            assert_eq!(run_outcome.session_step_count(), 0);
            assert!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .is_none()
            );
            assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::VisibleFrameTargetReached);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_joybus_host_wait_targets_apply_step_zero_program_updates_even_when_target_is_zero() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-step-zero-program-update-zero-joybus-target-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(46);
            let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
            let multiboot_payload_bytes = build_unblanked_backdrop_multiboot_payload();
            driver
                .load_machine_program(0, GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes))
                .unwrap();
            driver.step(GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT).unwrap();

            assert_eq!(driver.queued_completed_frame_publication_count(), 1);

            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramClearStep::new(0, 0).into())
                .unwrap();
            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_pending_joybus_host_work_batch_count(0),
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
            assert!(
                run_outcome
                    .pre_run_completed_frame_publication_batch_reports()
                    .is_empty()
            );
            assert_eq!(run_outcome.completed_frame_publication_count(), 0);
            assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
            assert_eq!(run_outcome.session_step_count(), 0);
            assert!(
                run_outcome.final_machine_media_views()[0]
                    .machine_load_report()
                    .is_none()
            );
            assert_eq!(run_outcome.termination(), HeadlessGbaLinkedSessionRunTermination::JoybusHostWorkTargetReached);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_configuration_can_target_pending_joybus_host_work() {
    assert_eq!(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_pending_joybus_host_work_wait()
            .run_mode(),
        HeadlessGbaLinkedSessionRunMode::UntilPendingJoybusHostWorkBatchCount {
            target_pending_joybus_host_work_batch_count: 1,
        }
    );
}

#[test]
fn run_configuration_can_target_visible_frame_publications() {
    assert_eq!(
        HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_target_visible_frame_publication_count(2)
            .run_mode(),
        HeadlessGbaLinkedSessionRunMode::UntilVisibleFramePublicationCount {
            target_visible_frame_publication_count: 2,
        }
    );
}

fn build_unblanked_backdrop_multiboot_payload() -> Vec<u8> {
    [
        0xE59F0014u32,
        0xE3A01000u32,
        0xE1C010B0u32,
        0xE59F000Cu32,
        0xE59F100Cu32,
        0xE1C010B0u32,
        0xEAFFFFFEu32,
        0x04000000u32,
        0x05000000u32,
        0x000003E0u32,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect()
}

fn build_unblanked_white_backdrop_multiboot_payload() -> Vec<u8> {
    [
        0xE59F0014u32,
        0xE3A01000u32,
        0xE1C010B0u32,
        0xE59F000Cu32,
        0xE59F100Cu32,
        0xE1C010B0u32,
        0xEAFFFFFEu32,
        0x04000000u32,
        0x05000000u32,
        0x00007FFFu32,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect()
}
