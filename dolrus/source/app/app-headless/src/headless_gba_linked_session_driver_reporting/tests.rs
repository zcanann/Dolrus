use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse, GbaGameBoyPlayerPendingJoybusHostCommand};
use emulation_gba_machine::{GbaMachineCompletedFrame, GbaMachineStepOutcome, GbaMachineVisibleFrame};
use emulation_session_orchestrator::{
    GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
    GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionStepOutcome, GbaLinkedSessionWaitedJoybusHostWorkBatch, GbaMultiplayerLinkStepOutcome,
    GbaNormalLinkStepOutcome,
};
use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId};

use super::{
    HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest, HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest,
    HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand, HeadlessGbaLinkedSessionJoybusHostCommandWaitReport, HeadlessGbaLinkedSessionRunReport,
    HeadlessGbaLinkedSessionServicedJoybusCommand, HeadlessGbaLinkedSessionStepReport,
};

#[test]
fn step_report_exposes_counts_and_blocked_state_from_pending_requests() {
    let session_id = SessionId(104);
    let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
    let transfer_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
        console_handle,
        GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0000, 0x0008, 0x1122_3344),
    );
    let blocked_step_report =
        HeadlessGbaLinkedSessionStepReport::new(build_step_outcome(2, 3, vec![GbaLinkedSessionJoybusHostCommandRequest::from(transfer_request)]));
    let unblocked_step_report = HeadlessGbaLinkedSessionStepReport::new(build_step_outcome(0, 1, Vec::new()));

    assert!(blocked_step_report.blocked_on_joybus_host_work());
    assert_eq!(blocked_step_report.completed_frame_publication_count(), 2);
    assert_eq!(blocked_step_report.machine_step_outcome_count(), 3);
    assert_eq!(blocked_step_report.pending_joybus_host_command_request_count(), 1);
    assert_eq!(
        expect_game_boy_player_blocked_request(blocked_step_report.pending_joybus_host_command_requests()[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert!(!unblocked_step_report.blocked_on_joybus_host_work());
    assert_eq!(unblocked_step_report.pending_joybus_host_command_request_count(), 0);
}

#[test]
fn wait_report_exposes_counts_from_pending_requests() {
    let session_id = SessionId(108);
    let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
    let transfer_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
        console_handle,
        GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0000, 0x0008, 0x1122_3344),
    );
    let wait_report = HeadlessGbaLinkedSessionJoybusHostCommandWaitReport::new(GbaLinkedSessionWaitedJoybusHostWorkBatch::new(
        build_completed_frame_publications(2),
        GbaLinkedSessionBlockedJoybusHostWorkBatch::new(vec![GbaLinkedSessionJoybusHostCommandRequest::from(transfer_request)], Vec::new()),
    ));

    assert_eq!(wait_report.completed_frame_publication_count(), 2);
    assert_eq!(wait_report.pending_joybus_host_command_request_count(), 1);
    assert_eq!(
        expect_game_boy_player_blocked_request(wait_report.pending_joybus_host_command_requests()[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
}

#[test]
fn blocked_joybus_host_work_reports_preserve_serviced_command_batches_by_session_step() {
    let session_id = SessionId(105);
    let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
    let transfer_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
        console_handle,
        GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0000, 0x0008, 0x1122_3344),
    );
    let poll_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
        console_handle,
        GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Poll, 0x0040, 0x0002, 0),
    );
    let mut run_report = HeadlessGbaLinkedSessionRunReport::default();

    run_report.record_blocked_joybus_host_work_batch(
        0,
        GbaLinkedSessionBlockedJoybusHostWorkBatch::new(
            vec![GbaLinkedSessionJoybusHostCommandRequest::from(transfer_request)],
            vec![HeadlessGbaLinkedSessionServicedJoybusCommand::game_boy_player(
                transfer_request,
                GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: 0x1122_3344,
                    status: 0x08,
                },
            )],
        ),
    );
    run_report.record_blocked_joybus_host_work_batch(
        1,
        GbaLinkedSessionBlockedJoybusHostWorkBatch::new(
            vec![GbaLinkedSessionJoybusHostCommandRequest::from(poll_request)],
            vec![HeadlessGbaLinkedSessionServicedJoybusCommand::game_boy_player(
                poll_request,
                GbaGameBoyPlayerJoybusResponse::Status { status: 0x02 },
            )],
        ),
    );

    assert_eq!(run_report.blocked_joybus_host_work_reports().len(), 2);
    assert_eq!(run_report.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
    assert_eq!(
        expect_game_boy_player_blocked_request(run_report.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(run_report.blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0])
            .request()
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(run_report.blocked_joybus_host_work_reports()[1].session_step_index(), 1);
    assert_eq!(
        expect_game_boy_player_blocked_request(run_report.blocked_joybus_host_work_reports()[1].pending_joybus_host_command_requests()[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Poll
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(run_report.blocked_joybus_host_work_reports()[1].serviced_joybus_commands()[0])
            .request()
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Poll
    );
}

#[test]
fn blocked_joybus_host_work_batches_preserve_pending_and_serviced_command_snapshots() {
    let session_id = SessionId(106);
    let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
    let transfer_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
        console_handle,
        GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0040, 0x0038, 0x1122_3344),
    );
    let blocked_batch = GbaLinkedSessionBlockedJoybusHostWorkBatch::new(
        vec![GbaLinkedSessionJoybusHostCommandRequest::from(transfer_request)],
        vec![HeadlessGbaLinkedSessionServicedJoybusCommand::game_boy_player(
            transfer_request,
            GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x1122_3344,
                status: 0x38,
            },
        )],
    );

    assert_eq!(blocked_batch.pending_joybus_host_command_requests().len(), 1);
    assert_eq!(
        expect_game_boy_player_blocked_request(blocked_batch.pending_joybus_host_command_requests()[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(blocked_batch.serviced_joybus_commands().len(), 1);
    assert_eq!(
        expect_game_boy_player_serviced_command(blocked_batch.serviced_joybus_commands()[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
    );
}

#[test]
fn run_reports_can_record_blocked_joybus_host_work_batches_by_session_step() {
    let session_id = SessionId(107);
    let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
    let transfer_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
        console_handle,
        GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0040, 0x0038, 0x1122_3344),
    );
    let blocked_batch = GbaLinkedSessionBlockedJoybusHostWorkBatch::new(
        vec![GbaLinkedSessionJoybusHostCommandRequest::from(transfer_request)],
        vec![HeadlessGbaLinkedSessionServicedJoybusCommand::game_boy_player(
            transfer_request,
            GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x1122_3344,
                status: 0x38,
            },
        )],
    );
    let mut run_report = HeadlessGbaLinkedSessionRunReport::default();

    run_report.record_blocked_joybus_host_work_batch(3, blocked_batch);

    assert_eq!(run_report.blocked_joybus_host_work_reports().len(), 1);
    assert_eq!(run_report.blocked_joybus_host_work_reports()[0].session_step_index(), 3);
    assert_eq!(run_report.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_request_count(), 1);
    assert_eq!(
        expect_game_boy_player_blocked_request(run_report.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
            .pending_command()
            .command(),
        GbaGameBoyPlayerJoybusCommand::Transfer
    );
    assert_eq!(
        expect_game_boy_player_serviced_command(run_report.blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0]).response(),
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
    );
}

#[test]
fn run_reports_can_discard_pre_run_completed_frame_publications_before_any_session_steps() {
    let mut run_report = HeadlessGbaLinkedSessionRunReport::default();

    run_report.record_completed_frame_publication_batch(None, build_completed_frame_publications(2));
    run_report.discard_pre_run_completed_frame_publications();

    assert!(
        run_report
            .completed_frame_publication_batch_reports()
            .is_empty()
    );
    assert!(run_report.completed_frame_publications().is_empty());
    assert_eq!(run_report.completed_frame_publication_count(), 0);
    assert_eq!(run_report.session_step_count(), 0);

    run_report.record_completed_frame_publication_batch(Some(0), build_completed_frame_publications(1));
    run_report.record_session_step();
    run_report.discard_pre_run_completed_frame_publications();

    assert_eq!(run_report.completed_frame_publication_batch_reports().len(), 1);
    assert_eq!(run_report.completed_frame_publication_batch_reports()[0].session_step_index(), Some(0));
    assert_eq!(run_report.completed_frame_publications().len(), 1);
    assert_eq!(run_report.completed_frame_publication_count(), 1);
    assert_eq!(run_report.session_step_count(), 1);
}

#[test]
fn run_reports_can_discard_a_completed_frame_publication_prefix_without_losing_the_retained_batch_tail() {
    let mut run_report = HeadlessGbaLinkedSessionRunReport::default();

    run_report.record_completed_frame_publication_batch(None, build_completed_frame_publications(2));
    run_report.record_completed_frame_publication_batch(Some(0), build_completed_frame_publications(2));

    run_report.discard_completed_frame_publication_prefix(3);

    assert_eq!(run_report.completed_frame_publication_count(), 1);
    assert_eq!(run_report.completed_frame_publications().len(), 1);
    assert_eq!(run_report.completed_frame_publication_batch_reports().len(), 1);
    assert_eq!(run_report.completed_frame_publication_batch_reports()[0].session_step_index(), Some(0));
    assert_eq!(run_report.completed_frame_publication_batch_reports()[0].completed_frame_publication_count(), 1);
}

fn expect_game_boy_player_blocked_request(
    blocked_request: HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest
) -> HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest {
    match blocked_request {
        GbaLinkedSessionJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => blocked_request,
    }
}

fn expect_game_boy_player_serviced_command(
    serviced_command: HeadlessGbaLinkedSessionServicedJoybusCommand
) -> HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand {
    match serviced_command {
        HeadlessGbaLinkedSessionServicedJoybusCommand::GameBoyPlayer(serviced_command) => serviced_command,
    }
}

fn build_step_outcome(
    completed_frame_publication_count: usize,
    machine_step_outcome_count: usize,
    pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
) -> GbaLinkedSessionStepOutcome {
    GbaLinkedSessionStepOutcome::new(
        vec![GbaMachineStepOutcome::default(); machine_step_outcome_count],
        GbaMultiplayerLinkStepOutcome::default(),
        GbaNormalLinkStepOutcome::default(),
        Vec::new(),
        build_completed_frame_publications(completed_frame_publication_count),
        pending_joybus_host_command_requests,
    )
}

fn build_completed_frame_publications(completed_frame_publication_count: usize) -> Vec<GbaLinkedSessionCompletedFramePublication> {
    let test_console_handle = ConsoleHandle::new(SessionId(999), 0, ConsoleKind::GameBoyAdvance);
    (0..completed_frame_publication_count)
        .map(|_publication_index| {
            GbaLinkedSessionCompletedFramePublication::new(
                test_console_handle,
                1,
                GbaMachineCompletedFrame::new(Default::default(), GbaMachineVisibleFrame::default()),
            )
        })
        .collect()
}
