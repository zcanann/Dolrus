use emulation_session_types::SessionId;

use super::super::{HeadlessGbaLinkedSessionRunConfiguration, HeadlessGbaLinkedSessionRunMode, run_gba_linked_session};
use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunTermination;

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
fn default_run_configuration_targets_completed_frame_publications() {
    assert_eq!(
        HeadlessGbaLinkedSessionRunConfiguration::default().run_mode(),
        HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
            target_completed_frame_publication_count: 1,
        }
    );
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
