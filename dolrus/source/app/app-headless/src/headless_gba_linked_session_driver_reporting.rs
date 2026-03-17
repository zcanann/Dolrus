use emulation_gba_link::GbaGameBoyPlayerJoybusResponse;
use emulation_session_orchestrator::{GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionJoybusHostCommandRequest};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionStepReport {
    completed_frame_publication_count: usize,
    machine_step_outcome_count: usize,
    pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
}

impl HeadlessGbaLinkedSessionStepReport {
    pub(crate) fn new(
        completed_frame_publication_count: usize,
        machine_step_outcome_count: usize,
        pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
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

    pub(crate) fn pending_joybus_host_command_requests(&self) -> &[GbaLinkedSessionJoybusHostCommandRequest] {
        &self.pending_joybus_host_command_requests
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionServicedJoybusCommand {
    request: GbaLinkedSessionJoybusHostCommandRequest,
    response: GbaGameBoyPlayerJoybusResponse,
}

impl HeadlessGbaLinkedSessionServicedJoybusCommand {
    pub(crate) fn new(
        request: GbaLinkedSessionJoybusHostCommandRequest,
        response: GbaGameBoyPlayerJoybusResponse,
    ) -> Self {
        Self { request, response }
    }

    pub const fn request(&self) -> &GbaLinkedSessionJoybusHostCommandRequest {
        &self.request
    }

    pub const fn response(&self) -> &GbaGameBoyPlayerJoybusResponse {
        &self.response
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
    pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
    serviced_joybus_commands: Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>,
    session_step_index: usize,
}

impl HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
    pub(crate) fn new(
        session_step_index: usize,
        pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
        serviced_joybus_commands: Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>,
    ) -> Self {
        Self {
            pending_joybus_host_command_requests,
            serviced_joybus_commands,
            session_step_index,
        }
    }

    pub fn pending_joybus_host_command_request_count(&self) -> usize {
        self.pending_joybus_host_command_requests.len()
    }

    pub fn pending_joybus_host_command_requests(&self) -> &[GbaLinkedSessionJoybusHostCommandRequest] {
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
        pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
        serviced_joybus_commands: Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>,
    ) {
        self.blocked_joybus_host_work_reports
            .push(HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport::new(
                session_step_index,
                pending_joybus_host_command_requests,
                serviced_joybus_commands,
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
    use emulation_gba_link::GbaGameBoyPlayerJoybusResponse;
    use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId};

    use super::{HeadlessGbaLinkedSessionRunReport, HeadlessGbaLinkedSessionServicedJoybusCommand, HeadlessGbaLinkedSessionStepReport};

    #[test]
    fn step_report_exposes_counts_and_blocked_state_from_pending_requests() {
        let session_id = SessionId(104);
        let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
        let transfer_request = emulation_session_orchestrator::GbaLinkedSessionJoybusHostCommandRequest::new(
            console_handle,
            emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Transfer.as_serial_joybus_command(),
            0x0000,
            0x0008,
            0x1122_3344,
        );
        let blocked_step_report = HeadlessGbaLinkedSessionStepReport::new(2, 3, vec![transfer_request]);
        let unblocked_step_report = HeadlessGbaLinkedSessionStepReport::new(0, 1, Vec::new());

        assert!(blocked_step_report.blocked_on_joybus_host_work());
        assert_eq!(blocked_step_report.completed_frame_publication_count(), 2);
        assert_eq!(blocked_step_report.machine_step_outcome_count(), 3);
        assert_eq!(blocked_step_report.pending_joybus_host_command_request_count(), 1);
        assert_eq!(
            blocked_step_report.pending_joybus_host_command_requests()[0].game_boy_player_joybus_command(),
            emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Transfer
        );
        assert!(!unblocked_step_report.blocked_on_joybus_host_work());
        assert_eq!(unblocked_step_report.pending_joybus_host_command_request_count(), 0);
    }

    #[test]
    fn blocked_joybus_host_work_reports_preserve_serviced_command_batches_by_session_step() {
        let session_id = SessionId(105);
        let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
        let transfer_request = emulation_session_orchestrator::GbaLinkedSessionJoybusHostCommandRequest::new(
            console_handle,
            emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Transfer.as_serial_joybus_command(),
            0x0000,
            0x0008,
            0x1122_3344,
        );
        let poll_request = emulation_session_orchestrator::GbaLinkedSessionJoybusHostCommandRequest::new(
            console_handle,
            emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Poll.as_serial_joybus_command(),
            0x0040,
            0x0002,
            0,
        );
        let mut run_report = HeadlessGbaLinkedSessionRunReport::default();

        run_report.record_blocked_on_joybus_host_work(
            0,
            vec![transfer_request],
            vec![HeadlessGbaLinkedSessionServicedJoybusCommand::new(
                transfer_request,
                GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: 0x1122_3344,
                    status: 0x08,
                },
            )],
        );
        run_report.record_blocked_on_joybus_host_work(
            1,
            vec![poll_request],
            vec![HeadlessGbaLinkedSessionServicedJoybusCommand::new(
                poll_request,
                GbaGameBoyPlayerJoybusResponse::Status { status: 0x02 },
            )],
        );

        assert_eq!(run_report.blocked_joybus_host_work_reports().len(), 2);
        assert_eq!(run_report.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
        assert_eq!(
            run_report.blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0]
                .request()
                .game_boy_player_joybus_command(),
            emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Transfer
        );
        assert_eq!(run_report.blocked_joybus_host_work_reports()[1].session_step_index(), 1);
        assert_eq!(
            run_report.blocked_joybus_host_work_reports()[1].serviced_joybus_commands()[0]
                .request()
                .game_boy_player_joybus_command(),
            emulation_gba_link::GbaGameBoyPlayerJoybusCommand::Poll
        );
    }
}
