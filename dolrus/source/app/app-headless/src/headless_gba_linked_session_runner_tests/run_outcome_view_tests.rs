use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_session_types::SessionId;

use super::super::{
    HeadlessGbaLinkedSessionAppliedInputUpdate, HeadlessGbaLinkedSessionDetailedReportEntryView, HeadlessGbaLinkedSessionRunConfiguration,
    run_gba_linked_session_with_driver, run_gba_linked_session_with_driver_and_owner_configuration, run_gba_linked_session_with_owner_configuration,
};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;

use super::test_support::{
    HeadlessGbaLinkedSessionJoybusHostTransferScriptTestExt, HeadlessGbaLinkedSessionJoybusModeScriptTestExt,
    HeadlessGbaLinkedSessionJoybusPacketScriptTestExt, expect_game_boy_player_blocked_request, expect_game_boy_player_serviced_command,
    game_boy_player_applied_joybus_host_transfer_update, game_boy_player_applied_joybus_mode_update, game_boy_player_applied_joybus_packet_update,
};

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
        expect_game_boy_player_blocked_request(session_step_timeline_views[0].blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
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
        expect_game_boy_player_serviced_command(session_step_timeline_views[0].blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0]).response(),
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
