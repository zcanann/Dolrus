use crate::headless_gba_linked_session_run_outcome::{HeadlessGbaLinkedSessionRunOutcome, HeadlessGbaLinkedSessionRunTermination};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HeadlessGbaLinkedSessionRunSummaryView {
    attached_console_count: usize,
    program_load_report_count: usize,
    applied_program_update_count: usize,
    applied_input_update_count: usize,
    applied_joybus_mode_update_count: usize,
    applied_joybus_host_transfer_update_count: usize,
    applied_joybus_packet_update_count: usize,
    completed_frame_publication_count: usize,
    serviced_joybus_command_count: usize,
    blocked_joybus_wait_count: usize,
    session_step_count: usize,
    first_frame_index: Option<u64>,
    last_frame_index: Option<u64>,
    first_frame_captured_scanline_count: Option<u16>,
    termination: HeadlessGbaLinkedSessionRunTermination,
}

impl HeadlessGbaLinkedSessionRunSummaryView {
    pub(crate) fn from_run_outcome(run_outcome: &HeadlessGbaLinkedSessionRunOutcome) -> Self {
        Self {
            attached_console_count: run_outcome.attached_console_count(),
            program_load_report_count: run_outcome.initial_machine_load_report_count(),
            applied_program_update_count: run_outcome.applied_program_update_count(),
            applied_input_update_count: run_outcome.applied_input_update_count(),
            applied_joybus_mode_update_count: run_outcome.applied_joybus_mode_update_count(),
            applied_joybus_host_transfer_update_count: run_outcome.applied_joybus_host_transfer_update_count(),
            applied_joybus_packet_update_count: run_outcome.applied_joybus_packet_update_count(),
            completed_frame_publication_count: run_outcome.completed_frame_publication_count(),
            serviced_joybus_command_count: run_outcome
                .blocked_joybus_host_work_reports()
                .iter()
                .map(|blocked_joybus_host_work_report| blocked_joybus_host_work_report.serviced_joybus_commands().len())
                .sum(),
            blocked_joybus_wait_count: run_outcome.blocked_joybus_host_work_reports().len(),
            session_step_count: run_outcome.session_step_count(),
            first_frame_index: run_outcome.first_frame_index(),
            last_frame_index: run_outcome.last_frame_index(),
            first_frame_captured_scanline_count: run_outcome.first_frame_captured_scanline_count(),
            termination: run_outcome.termination(),
        }
    }

    pub(crate) const fn attached_console_count(&self) -> usize {
        self.attached_console_count
    }

    pub(crate) const fn program_load_report_count(&self) -> usize {
        self.program_load_report_count
    }

    pub(crate) const fn applied_program_update_count(&self) -> usize {
        self.applied_program_update_count
    }

    pub(crate) const fn applied_input_update_count(&self) -> usize {
        self.applied_input_update_count
    }

    pub(crate) const fn applied_joybus_mode_update_count(&self) -> usize {
        self.applied_joybus_mode_update_count
    }

    pub(crate) const fn applied_joybus_host_transfer_update_count(&self) -> usize {
        self.applied_joybus_host_transfer_update_count
    }

    pub(crate) const fn applied_joybus_packet_update_count(&self) -> usize {
        self.applied_joybus_packet_update_count
    }

    pub(crate) const fn completed_frame_publication_count(&self) -> usize {
        self.completed_frame_publication_count
    }

    pub(crate) const fn serviced_joybus_command_count(&self) -> usize {
        self.serviced_joybus_command_count
    }

    pub(crate) const fn blocked_joybus_wait_count(&self) -> usize {
        self.blocked_joybus_wait_count
    }

    pub(crate) const fn session_step_count(&self) -> usize {
        self.session_step_count
    }

    pub(crate) const fn first_frame_index(&self) -> Option<u64> {
        self.first_frame_index
    }

    pub(crate) const fn last_frame_index(&self) -> Option<u64> {
        self.last_frame_index
    }

    pub(crate) const fn first_frame_captured_scanline_count(&self) -> Option<u16> {
        self.first_frame_captured_scanline_count
    }

    pub(crate) const fn termination(&self) -> HeadlessGbaLinkedSessionRunTermination {
        self.termination
    }
}

#[cfg(test)]
mod tests {
    use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse, GbaGameBoyPlayerPendingJoybusHostCommand};
    use emulation_gba_machine::{GbaMachineCompletedFrame, GbaMachineVisibleFrame};
    use emulation_session_orchestrator::{
        GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
        GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionServicedJoybusHostCommand,
    };
    use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId};

    use super::HeadlessGbaLinkedSessionRunSummaryView;
    use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
    use crate::headless_gba_linked_session_applied_joybus_packet_update::{
        HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate,
    };
    use crate::headless_gba_linked_session_applied_program_update::{
        HeadlessGbaLinkedSessionAppliedProgramClearUpdate, HeadlessGbaLinkedSessionAppliedProgramUpdate,
    };
    use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionRunReport;
    use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineMediaSnapshot;
    use crate::headless_gba_linked_session_owner_step_results::HeadlessGbaLinkedSessionOwnerStepResults;
    use crate::headless_gba_linked_session_run_outcome::{HeadlessGbaLinkedSessionRunOutcome, HeadlessGbaLinkedSessionRunTermination};

    #[test]
    fn summary_view_aggregates_serviced_joybus_counts_and_frame_identity() {
        let session_id = SessionId(510);
        let mut run_report = HeadlessGbaLinkedSessionRunReport::default();
        run_report.record_blocked_joybus_host_work_batch(0, build_blocked_joybus_host_work_batch(session_id, 0x1122_3344));
        run_report.record_blocked_joybus_host_work_batch(1, build_blocked_joybus_host_work_batch(session_id, 0x5566_7788));
        run_report.record_completed_frame_publication_batch(Some(1), build_completed_frame_publications(session_id, 2));
        run_report.record_session_step();
        run_report.record_session_step();
        let run_outcome = HeadlessGbaLinkedSessionRunOutcome::new(
            session_id,
            1,
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default()],
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default()],
            vec![None],
            HeadlessGbaLinkedSessionOwnerStepResults {
                applied_program_updates: vec![HeadlessGbaLinkedSessionAppliedProgramUpdate::from(
                    HeadlessGbaLinkedSessionAppliedProgramClearUpdate::new(
                        0,
                        0,
                        HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
                        HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
                    ),
                )],
                applied_input_updates: vec![HeadlessGbaLinkedSessionAppliedInputUpdate::new(
                    1, 0, 0x0001, false,
                )],
                applied_joybus_packet_updates: vec![HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::from(
                    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate::new(
                        1,
                        0,
                        GbaGameBoyPlayerJoybusCommand::Poll,
                        GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                    ),
                )],
                ..HeadlessGbaLinkedSessionOwnerStepResults::default()
            },
            run_report,
            HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached,
        );

        let summary_view = HeadlessGbaLinkedSessionRunSummaryView::from_run_outcome(&run_outcome);

        assert_eq!(summary_view.attached_console_count(), 1);
        assert_eq!(summary_view.program_load_report_count(), 0);
        assert_eq!(summary_view.applied_program_update_count(), 1);
        assert_eq!(summary_view.applied_input_update_count(), 1);
        assert_eq!(summary_view.applied_joybus_mode_update_count(), 0);
        assert_eq!(summary_view.applied_joybus_host_transfer_update_count(), 0);
        assert_eq!(summary_view.applied_joybus_packet_update_count(), 1);
        assert_eq!(summary_view.completed_frame_publication_count(), 2);
        assert_eq!(summary_view.serviced_joybus_command_count(), 2);
        assert_eq!(summary_view.blocked_joybus_wait_count(), 2);
        assert_eq!(summary_view.session_step_count(), 2);
        assert_eq!(summary_view.first_frame_index(), Some(0));
        assert_eq!(summary_view.last_frame_index(), Some(0));
        assert_eq!(summary_view.first_frame_captured_scanline_count(), Some(0));
        assert_eq!(summary_view.termination(), HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached);
    }

    fn build_blocked_joybus_host_work_batch(
        session_id: SessionId,
        joybus_transmit_data: u32,
    ) -> GbaLinkedSessionBlockedJoybusHostWorkBatch {
        let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);
        let transfer_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
            console_handle,
            GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0040, 0x0038, joybus_transmit_data),
        );

        GbaLinkedSessionBlockedJoybusHostWorkBatch::new(
            vec![GbaLinkedSessionJoybusHostCommandRequest::from(transfer_request)],
            vec![GbaLinkedSessionServicedJoybusHostCommand::game_boy_player(
                transfer_request,
                GbaGameBoyPlayerJoybusResponse::TransferData {
                    transmit_data: joybus_transmit_data,
                    status: 0x38,
                },
            )],
        )
    }

    fn build_completed_frame_publications(
        session_id: SessionId,
        completed_frame_publication_count: usize,
    ) -> Vec<GbaLinkedSessionCompletedFramePublication> {
        let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);

        (0..completed_frame_publication_count)
            .map(|frame_offset| {
                GbaLinkedSessionCompletedFramePublication::new(
                    console_handle,
                    frame_offset as u32 + 1,
                    GbaMachineCompletedFrame::new(Default::default(), GbaMachineVisibleFrame::new()),
                )
            })
            .collect()
    }
}
