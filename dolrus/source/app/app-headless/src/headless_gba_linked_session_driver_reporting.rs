use emulation_session_orchestrator::{
    GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionJoybusHostCommandRequest,
    GbaLinkedSessionServicedJoybusHostCommand, GbaLinkedSessionStepOutcome,
};
#[cfg(test)]
use emulation_session_orchestrator::{
    GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest, GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand, GbaLinkedSessionWaitedJoybusHostWorkBatch,
};

pub type HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest = GbaLinkedSessionJoybusHostCommandRequest;
#[cfg(test)]
pub type HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest;
#[cfg(test)]
pub type HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand = GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand;
pub type HeadlessGbaLinkedSessionServicedJoybusCommand = GbaLinkedSessionServicedJoybusHostCommand;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionStepReport {
    step_outcome: GbaLinkedSessionStepOutcome,
}

impl HeadlessGbaLinkedSessionStepReport {
    pub(crate) fn new(step_outcome: GbaLinkedSessionStepOutcome) -> Self {
        Self { step_outcome }
    }

    #[cfg(test)]
    pub fn blocked_on_joybus_host_work(&self) -> bool {
        self.step_outcome.blocked_on_joybus_host_work()
    }

    #[cfg(test)]
    pub fn completed_frame_publication_count(&self) -> usize {
        self.step_outcome.completed_frame_publications().len()
    }

    #[cfg(test)]
    pub fn machine_step_outcome_count(&self) -> usize {
        self.step_outcome.machine_step_outcomes().len()
    }

    #[cfg(test)]
    pub fn pending_joybus_host_command_request_count(&self) -> usize {
        self.step_outcome.pending_joybus_host_command_requests().len()
    }

    #[cfg(test)]
    pub(crate) fn pending_joybus_host_command_requests(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest] {
        self.step_outcome.pending_joybus_host_command_requests()
    }
}

#[cfg(test)]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionJoybusHostCommandWaitReport {
    waited_batch: GbaLinkedSessionWaitedJoybusHostWorkBatch,
}

#[cfg(test)]
impl HeadlessGbaLinkedSessionJoybusHostCommandWaitReport {
    pub(crate) fn new(waited_batch: GbaLinkedSessionWaitedJoybusHostWorkBatch) -> Self {
        Self { waited_batch }
    }

    #[cfg(test)]
    pub fn completed_frame_publication_count(&self) -> usize {
        self.waited_batch.completed_frame_publications().len()
    }

    pub fn pending_joybus_host_command_request_count(&self) -> usize {
        self.waited_batch
            .blocked_joybus_host_work_batch()
            .pending_joybus_host_command_requests()
            .len()
    }

    pub fn pending_joybus_host_command_requests(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest] {
        self.waited_batch
            .blocked_joybus_host_work_batch()
            .pending_joybus_host_command_requests()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
    blocked_joybus_host_work_batch: GbaLinkedSessionBlockedJoybusHostWorkBatch,
    session_step_index: usize,
}

impl HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
    pub(crate) fn new(
        session_step_index: usize,
        blocked_joybus_host_work_batch: GbaLinkedSessionBlockedJoybusHostWorkBatch,
    ) -> Self {
        Self {
            blocked_joybus_host_work_batch,
            session_step_index,
        }
    }

    pub fn pending_joybus_host_command_request_count(&self) -> usize {
        self.blocked_joybus_host_work_batch
            .pending_joybus_host_command_requests()
            .len()
    }

    pub fn pending_joybus_host_command_requests(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest] {
        self.blocked_joybus_host_work_batch
            .pending_joybus_host_command_requests()
    }

    pub fn serviced_joybus_commands(&self) -> &[HeadlessGbaLinkedSessionServicedJoybusCommand] {
        self.blocked_joybus_host_work_batch.serviced_joybus_commands()
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport {
    completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
    session_step_index: Option<usize>,
}

impl HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport {
    pub(crate) fn new(
        session_step_index: Option<usize>,
        completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
    ) -> Self {
        Self {
            completed_frame_publications,
            session_step_index,
        }
    }

    pub fn completed_frame_publication_count(&self) -> usize {
        self.completed_frame_publications.len()
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        &self.completed_frame_publications
    }

    pub const fn session_step_index(&self) -> Option<usize> {
        self.session_step_index
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionRunReport {
    blocked_joybus_host_work_reports: Vec<HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport>,
    completed_frame_publication_batch_reports: Vec<HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport>,
    completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
    session_step_count: usize,
}

impl HeadlessGbaLinkedSessionRunReport {
    pub(crate) fn record_completed_frame_publication_batch(
        &mut self,
        session_step_index: Option<usize>,
        completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
    ) {
        if completed_frame_publications.is_empty() {
            return;
        }

        self.completed_frame_publication_batch_reports
            .push(HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport::new(
                session_step_index,
                completed_frame_publications.clone(),
            ));
        self.completed_frame_publications
            .extend(completed_frame_publications);
    }

    pub(crate) fn record_blocked_joybus_host_work_batch(
        &mut self,
        session_step_index: usize,
        blocked_batch: GbaLinkedSessionBlockedJoybusHostWorkBatch,
    ) {
        self.blocked_joybus_host_work_reports
            .push(HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport::new(session_step_index, blocked_batch));
    }

    pub(crate) fn record_session_step(&mut self) {
        self.session_step_count += 1;
    }

    pub(crate) fn discard_pre_run_completed_frame_publications(&mut self) {
        if self.session_step_count != 0 {
            return;
        }

        self.completed_frame_publication_batch_reports.clear();
        self.completed_frame_publications.clear();
    }

    pub fn blocked_joybus_host_work_reports(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport] {
        &self.blocked_joybus_host_work_reports
    }

    pub fn completed_frame_publication_batch_reports(&self) -> &[HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport] {
        &self.completed_frame_publication_batch_reports
    }

    pub fn completed_frame_publication_count(&self) -> usize {
        self.completed_frame_publications.len()
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        &self.completed_frame_publications
    }

    pub const fn session_step_count(&self) -> usize {
        self.session_step_count
    }
}

#[cfg(test)]
mod tests {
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
            .map(|frame_offset| {
                GbaLinkedSessionCompletedFramePublication::new(
                    test_console_handle,
                    frame_offset as u32 + 1,
                    GbaMachineCompletedFrame::new(Default::default(), GbaMachineVisibleFrame::default()),
                )
            })
            .collect()
    }
}
