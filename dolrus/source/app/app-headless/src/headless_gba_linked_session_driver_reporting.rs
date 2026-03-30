use emulation_gba_link::GbaGameBoyPlayerJoybusResponse;
use emulation_session_orchestrator::{
    GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
    GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand, GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionServicedJoybusHostCommand,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionStepReport {
    completed_frame_publication_count: usize,
    machine_step_outcome_count: usize,
    pending_joybus_host_command_requests: Vec<HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest>,
}

impl HeadlessGbaLinkedSessionStepReport {
    pub(crate) fn new(
        completed_frame_publication_count: usize,
        machine_step_outcome_count: usize,
        pending_joybus_host_command_requests: Vec<HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest>,
    ) -> Self {
        Self {
            completed_frame_publication_count,
            machine_step_outcome_count,
            pending_joybus_host_command_requests,
        }
    }

    pub fn blocked_on_joybus_host_work(&self) -> bool {
        !self.pending_joybus_host_command_requests.is_empty()
    }

    #[cfg(test)]
    pub const fn completed_frame_publication_count(&self) -> usize {
        self.completed_frame_publication_count
    }

    #[cfg(test)]
    pub const fn machine_step_outcome_count(&self) -> usize {
        self.machine_step_outcome_count
    }

    pub fn pending_joybus_host_command_request_count(&self) -> usize {
        self.pending_joybus_host_command_requests.len()
    }

    pub(crate) fn pending_joybus_host_command_requests(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest] {
        &self.pending_joybus_host_command_requests
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand {
    request: GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
    response: GbaGameBoyPlayerJoybusResponse,
}

impl HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand {
    pub(crate) const fn new(
        request: GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
        response: GbaGameBoyPlayerJoybusResponse,
    ) -> Self {
        Self { request, response }
    }

    pub const fn request(&self) -> GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest {
        self.request
    }

    pub const fn response(&self) -> GbaGameBoyPlayerJoybusResponse {
        self.response
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionServicedJoybusCommand {
    GameBoyPlayer(HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand),
}

impl From<HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand> for HeadlessGbaLinkedSessionServicedJoybusCommand {
    fn from(serviced_command: HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand) -> Self {
        Self::GameBoyPlayer(serviced_command)
    }
}

impl From<GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand> for HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand {
    fn from(serviced_command: GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand) -> Self {
        Self::new(serviced_command.request(), serviced_command.response())
    }
}

impl From<GbaLinkedSessionServicedJoybusHostCommand> for HeadlessGbaLinkedSessionServicedJoybusCommand {
    fn from(serviced_command: GbaLinkedSessionServicedJoybusHostCommand) -> Self {
        match serviced_command {
            GbaLinkedSessionServicedJoybusHostCommand::GameBoyPlayer(serviced_command) => {
                HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand::from(serviced_command).into()
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest {
    request: GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
}

impl HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest {
    pub(crate) const fn new(request: GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest) -> Self {
        Self { request }
    }

    pub const fn request(&self) -> GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest {
        self.request
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest {
    GameBoyPlayer(HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest),
}

impl From<HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest> for HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest {
    fn from(blocked_request: HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest) -> Self {
        Self::GameBoyPlayer(blocked_request)
    }
}

impl From<GbaLinkedSessionJoybusHostCommandRequest> for HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest {
    fn from(request: GbaLinkedSessionJoybusHostCommandRequest) -> Self {
        match request {
            GbaLinkedSessionJoybusHostCommandRequest::GameBoyPlayer(request) => {
                HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest::new(request).into()
            }
        }
    }
}

impl HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest {
    pub(crate) const fn to_linked_session_request(self) -> GbaLinkedSessionJoybusHostCommandRequest {
        match self {
            Self::GameBoyPlayer(blocked_request) => GbaLinkedSessionJoybusHostCommandRequest::GameBoyPlayer(blocked_request.request()),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
    pending_joybus_host_command_requests: Vec<HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest>,
    serviced_joybus_commands: Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>,
    session_step_index: usize,
}

impl HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
    pub(crate) fn new(
        session_step_index: usize,
        pending_joybus_host_command_requests: Vec<HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest>,
        serviced_joybus_commands: Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>,
    ) -> Self {
        Self {
            pending_joybus_host_command_requests,
            serviced_joybus_commands,
            session_step_index,
        }
    }

    pub(crate) fn from_waited_batch(
        session_step_index: usize,
        waited_batch: HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch,
    ) -> Self {
        let (pending_joybus_host_command_requests, serviced_joybus_commands) = waited_batch.into_parts();

        Self::new(session_step_index, pending_joybus_host_command_requests, serviced_joybus_commands)
    }

    pub fn pending_joybus_host_command_request_count(&self) -> usize {
        self.pending_joybus_host_command_requests.len()
    }

    pub fn pending_joybus_host_command_requests(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest] {
        &self.pending_joybus_host_command_requests
    }

    pub fn serviced_joybus_commands(&self) -> &[HeadlessGbaLinkedSessionServicedJoybusCommand] {
        &self.serviced_joybus_commands
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch {
    pending_joybus_host_command_requests: Vec<HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest>,
    serviced_joybus_commands: Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>,
}

impl HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch {
    pub(crate) fn from_blocked_batch(blocked_batch: GbaLinkedSessionBlockedJoybusHostWorkBatch) -> Self {
        let (pending_joybus_host_command_requests, serviced_joybus_commands) = blocked_batch.into_parts();

        Self::new(
            pending_joybus_host_command_requests
                .into_iter()
                .map(HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::from)
                .collect(),
            serviced_joybus_commands
                .into_iter()
                .map(HeadlessGbaLinkedSessionServicedJoybusCommand::from)
                .collect(),
        )
    }

    pub(crate) fn new(
        pending_joybus_host_command_requests: Vec<HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest>,
        serviced_joybus_commands: Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>,
    ) -> Self {
        Self {
            pending_joybus_host_command_requests,
            serviced_joybus_commands,
        }
    }

    pub fn pending_joybus_host_command_request_count(&self) -> usize {
        self.pending_joybus_host_command_requests.len()
    }

    pub fn pending_joybus_host_command_requests(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest] {
        &self.pending_joybus_host_command_requests
    }

    pub fn serviced_joybus_command_count(&self) -> usize {
        self.serviced_joybus_commands.len()
    }

    pub fn serviced_joybus_commands(&self) -> &[HeadlessGbaLinkedSessionServicedJoybusCommand] {
        &self.serviced_joybus_commands
    }

    pub(crate) fn into_parts(
        self
    ) -> (
        Vec<HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest>,
        Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>,
    ) {
        (self.pending_joybus_host_command_requests, self.serviced_joybus_commands)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HeadlessGbaLinkedSessionSteppedJoybusHostWorkOutcome {
    step_report: HeadlessGbaLinkedSessionStepReport,
    blocked_joybus_host_work_batch: Option<HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch>,
}

impl HeadlessGbaLinkedSessionSteppedJoybusHostWorkOutcome {
    pub(crate) fn new(
        step_report: HeadlessGbaLinkedSessionStepReport,
        blocked_joybus_host_work_batch: Option<HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch>,
    ) -> Self {
        Self {
            step_report,
            blocked_joybus_host_work_batch,
        }
    }

    pub(crate) fn into_parts(self) -> (HeadlessGbaLinkedSessionStepReport, Option<HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch>) {
        (self.step_report, self.blocked_joybus_host_work_batch)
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

    pub(crate) fn record_blocked_on_joybus_host_work(
        &mut self,
        session_step_index: usize,
        pending_joybus_host_command_requests: Vec<HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest>,
        serviced_joybus_commands: Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>,
    ) {
        self.blocked_joybus_host_work_reports
            .push(HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport::new(
                session_step_index,
                pending_joybus_host_command_requests,
                serviced_joybus_commands,
            ));
    }

    pub(crate) fn record_waited_joybus_host_work(
        &mut self,
        session_step_index: usize,
        waited_batch: HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch,
    ) {
        self.blocked_joybus_host_work_reports
            .push(HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport::from_waited_batch(
                session_step_index,
                waited_batch,
            ));
    }

    pub(crate) fn record_session_step(&mut self) {
        self.session_step_count += 1;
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
    use emulation_session_orchestrator::{GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest, GbaLinkedSessionJoybusHostCommandRequest};
    use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId};

    use super::{
        HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest, HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest,
        HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand, HeadlessGbaLinkedSessionRunReport, HeadlessGbaLinkedSessionServicedJoybusCommand,
        HeadlessGbaLinkedSessionStepReport, HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch,
    };

    #[test]
    fn step_report_exposes_counts_and_blocked_state_from_pending_requests() {
        let session_id = SessionId(104);
        let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
        let transfer_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
            console_handle,
            GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0000, 0x0008, 0x1122_3344),
        );
        let blocked_step_report = HeadlessGbaLinkedSessionStepReport::new(
            2,
            3,
            vec![HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::from(
                GbaLinkedSessionJoybusHostCommandRequest::from(transfer_request),
            )],
        );
        let unblocked_step_report = HeadlessGbaLinkedSessionStepReport::new(0, 1, Vec::new());

        assert!(blocked_step_report.blocked_on_joybus_host_work());
        assert_eq!(blocked_step_report.completed_frame_publication_count(), 2);
        assert_eq!(blocked_step_report.machine_step_outcome_count(), 3);
        assert_eq!(blocked_step_report.pending_joybus_host_command_request_count(), 1);
        assert_eq!(
            expect_game_boy_player_blocked_request(blocked_step_report.pending_joybus_host_command_requests()[0])
                .request()
                .pending_command()
                .command(),
            GbaGameBoyPlayerJoybusCommand::Transfer
        );
        assert!(!unblocked_step_report.blocked_on_joybus_host_work());
        assert_eq!(unblocked_step_report.pending_joybus_host_command_request_count(), 0);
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

        run_report.record_blocked_on_joybus_host_work(
            0,
            vec![HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::from(
                GbaLinkedSessionJoybusHostCommandRequest::from(transfer_request),
            )],
            vec![
                HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand::new(
                    transfer_request,
                    GbaGameBoyPlayerJoybusResponse::TransferData {
                        transmit_data: 0x1122_3344,
                        status: 0x08,
                    },
                )
                .into(),
            ],
        );
        run_report.record_blocked_on_joybus_host_work(
            1,
            vec![HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::from(
                GbaLinkedSessionJoybusHostCommandRequest::from(poll_request),
            )],
            vec![HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand::new(poll_request, GbaGameBoyPlayerJoybusResponse::Status { status: 0x02 }).into()],
        );

        assert_eq!(run_report.blocked_joybus_host_work_reports().len(), 2);
        assert_eq!(run_report.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
        assert_eq!(
            expect_game_boy_player_blocked_request(run_report.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
                .request()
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
                .request()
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
    fn waited_joybus_host_work_batches_preserve_pending_and_serviced_command_snapshots() {
        let session_id = SessionId(106);
        let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
        let transfer_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
            console_handle,
            GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0040, 0x0038, 0x1122_3344),
        );
        let waited_batch = HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch::new(
            vec![HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::from(
                GbaLinkedSessionJoybusHostCommandRequest::from(transfer_request),
            )],
            vec![
                HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand::new(
                    transfer_request,
                    GbaGameBoyPlayerJoybusResponse::TransferData {
                        transmit_data: 0x1122_3344,
                        status: 0x38,
                    },
                )
                .into(),
            ],
        );

        assert_eq!(waited_batch.pending_joybus_host_command_request_count(), 1);
        assert_eq!(
            expect_game_boy_player_blocked_request(waited_batch.pending_joybus_host_command_requests()[0])
                .request()
                .pending_command()
                .command(),
            GbaGameBoyPlayerJoybusCommand::Transfer
        );
        assert_eq!(waited_batch.serviced_joybus_command_count(), 1);
        assert_eq!(
            expect_game_boy_player_serviced_command(waited_batch.serviced_joybus_commands()[0]).response(),
            GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x1122_3344,
                status: 0x38,
            }
        );
    }

    #[test]
    fn run_reports_can_record_waited_joybus_host_work_batches_by_session_step() {
        let session_id = SessionId(107);
        let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
        let transfer_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
            console_handle,
            GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0040, 0x0038, 0x1122_3344),
        );
        let waited_batch = HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch::new(
            vec![HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::from(
                GbaLinkedSessionJoybusHostCommandRequest::from(transfer_request),
            )],
            vec![
                HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand::new(
                    transfer_request,
                    GbaGameBoyPlayerJoybusResponse::TransferData {
                        transmit_data: 0x1122_3344,
                        status: 0x38,
                    },
                )
                .into(),
            ],
        );
        let mut run_report = HeadlessGbaLinkedSessionRunReport::default();

        run_report.record_waited_joybus_host_work(3, waited_batch);

        assert_eq!(run_report.blocked_joybus_host_work_reports().len(), 1);
        assert_eq!(run_report.blocked_joybus_host_work_reports()[0].session_step_index(), 3);
        assert_eq!(run_report.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_request_count(), 1);
        assert_eq!(
            expect_game_boy_player_blocked_request(run_report.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0])
                .request()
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
}
