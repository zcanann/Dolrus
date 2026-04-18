use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate;
use crate::headless_gba_linked_session_applied_joybus_mode_update::HeadlessGbaLinkedSessionAppliedJoybusModeUpdate;
use crate::headless_gba_linked_session_applied_joybus_packet_update::HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate;
use crate::headless_gba_linked_session_applied_program_update::HeadlessGbaLinkedSessionAppliedProgramUpdate;
use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport, HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport,
};

#[derive(Clone, Copy)]
pub(crate) struct HeadlessGbaLinkedSessionSessionStepView<'a> {
    applied_program_updates: &'a [HeadlessGbaLinkedSessionAppliedProgramUpdate],
    applied_input_updates: &'a [HeadlessGbaLinkedSessionAppliedInputUpdate],
    applied_joybus_mode_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusModeUpdate],
    applied_joybus_host_transfer_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate],
    applied_joybus_packet_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate],
    blocked_joybus_host_work_reports: &'a [HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport],
    completed_frame_publication_batch_reports: &'a [HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport],
}

impl<'a> HeadlessGbaLinkedSessionSessionStepView<'a> {
    const fn new(
        applied_program_updates: &'a [HeadlessGbaLinkedSessionAppliedProgramUpdate],
        applied_input_updates: &'a [HeadlessGbaLinkedSessionAppliedInputUpdate],
        applied_joybus_mode_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusModeUpdate],
        applied_joybus_host_transfer_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate],
        applied_joybus_packet_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate],
        blocked_joybus_host_work_reports: &'a [HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport],
        completed_frame_publication_batch_reports: &'a [HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport],
    ) -> Self {
        Self {
            applied_program_updates,
            applied_input_updates,
            applied_joybus_mode_updates,
            applied_joybus_host_transfer_updates,
            applied_joybus_packet_updates,
            blocked_joybus_host_work_reports,
            completed_frame_publication_batch_reports,
        }
    }

    pub(crate) fn applied_program_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedProgramUpdate] {
        self.applied_program_updates
    }

    pub(crate) fn applied_input_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedInputUpdate] {
        self.applied_input_updates
    }

    pub(crate) fn applied_joybus_mode_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedJoybusModeUpdate] {
        self.applied_joybus_mode_updates
    }

    pub(crate) fn applied_joybus_host_transfer_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate] {
        self.applied_joybus_host_transfer_updates
    }

    pub(crate) fn applied_joybus_packet_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate] {
        self.applied_joybus_packet_updates
    }

    pub(crate) fn blocked_joybus_host_work_reports(&self) -> &'a [HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport] {
        self.blocked_joybus_host_work_reports
    }

    pub(crate) fn completed_frame_publication_batch_reports(&self) -> &'a [HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport] {
        self.completed_frame_publication_batch_reports
    }

    pub(crate) fn completed_frame_publication_count(&self) -> usize {
        self.completed_frame_publication_batch_reports
            .iter()
            .map(HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport::completed_frame_publication_count)
            .sum()
    }

    pub(crate) fn first_frame_index(&self) -> Option<u64> {
        self.completed_frame_publication_batch_reports
            .iter()
            .filter_map(HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport::first_frame_index)
            .min()
    }

    pub(crate) fn last_frame_index(&self) -> Option<u64> {
        self.completed_frame_publication_batch_reports
            .iter()
            .filter_map(HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport::last_frame_index)
            .max()
    }
}

pub(crate) struct HeadlessGbaLinkedSessionSessionStepViewIter<'a> {
    next_session_step_index: usize,
    session_step_count: usize,
    remaining_applied_program_updates: &'a [HeadlessGbaLinkedSessionAppliedProgramUpdate],
    remaining_applied_input_updates: &'a [HeadlessGbaLinkedSessionAppliedInputUpdate],
    remaining_applied_joybus_mode_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusModeUpdate],
    remaining_applied_joybus_host_transfer_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate],
    remaining_applied_joybus_packet_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate],
    remaining_blocked_joybus_host_work_reports: &'a [HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport],
    remaining_completed_frame_publication_batch_reports: &'a [HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport],
}

impl<'a> HeadlessGbaLinkedSessionSessionStepViewIter<'a> {
    pub(crate) const fn new(
        session_step_count: usize,
        applied_program_updates: &'a [HeadlessGbaLinkedSessionAppliedProgramUpdate],
        applied_input_updates: &'a [HeadlessGbaLinkedSessionAppliedInputUpdate],
        applied_joybus_mode_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusModeUpdate],
        applied_joybus_host_transfer_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate],
        applied_joybus_packet_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate],
        blocked_joybus_host_work_reports: &'a [HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport],
        completed_frame_publication_batch_reports: &'a [HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport],
    ) -> Self {
        Self {
            next_session_step_index: 0,
            session_step_count,
            remaining_applied_program_updates: applied_program_updates,
            remaining_applied_input_updates: applied_input_updates,
            remaining_applied_joybus_mode_updates: applied_joybus_mode_updates,
            remaining_applied_joybus_host_transfer_updates: applied_joybus_host_transfer_updates,
            remaining_applied_joybus_packet_updates: applied_joybus_packet_updates,
            remaining_blocked_joybus_host_work_reports: blocked_joybus_host_work_reports,
            remaining_completed_frame_publication_batch_reports: completed_frame_publication_batch_reports,
        }
    }
}

impl<'a> Iterator for HeadlessGbaLinkedSessionSessionStepViewIter<'a> {
    type Item = HeadlessGbaLinkedSessionSessionStepView<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next_session_step_index >= self.session_step_count {
            return None;
        }

        let session_step_index = self.next_session_step_index;
        self.next_session_step_index += 1;

        let (applied_program_updates, remaining_applied_program_updates) = split_session_step_prefix(
            self.remaining_applied_program_updates,
            session_step_index,
            HeadlessGbaLinkedSessionAppliedProgramUpdate::session_step_index,
        );
        self.remaining_applied_program_updates = remaining_applied_program_updates;

        let (applied_input_updates, remaining_applied_input_updates) = split_session_step_prefix(
            self.remaining_applied_input_updates,
            session_step_index,
            HeadlessGbaLinkedSessionAppliedInputUpdate::session_step_index,
        );
        self.remaining_applied_input_updates = remaining_applied_input_updates;

        let (applied_joybus_mode_updates, remaining_applied_joybus_mode_updates) = split_session_step_prefix(
            self.remaining_applied_joybus_mode_updates,
            session_step_index,
            HeadlessGbaLinkedSessionAppliedJoybusModeUpdate::session_step_index,
        );
        self.remaining_applied_joybus_mode_updates = remaining_applied_joybus_mode_updates;

        let (applied_joybus_host_transfer_updates, remaining_applied_joybus_host_transfer_updates) = split_session_step_prefix(
            self.remaining_applied_joybus_host_transfer_updates,
            session_step_index,
            HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate::session_step_index,
        );
        self.remaining_applied_joybus_host_transfer_updates = remaining_applied_joybus_host_transfer_updates;

        let (applied_joybus_packet_updates, remaining_applied_joybus_packet_updates) = split_session_step_prefix(
            self.remaining_applied_joybus_packet_updates,
            session_step_index,
            HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::session_step_index,
        );
        self.remaining_applied_joybus_packet_updates = remaining_applied_joybus_packet_updates;

        let (blocked_joybus_host_work_reports, remaining_blocked_joybus_host_work_reports) = split_session_step_prefix(
            self.remaining_blocked_joybus_host_work_reports,
            session_step_index,
            HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport::session_step_index,
        );
        self.remaining_blocked_joybus_host_work_reports = remaining_blocked_joybus_host_work_reports;

        let (completed_frame_publication_batch_reports, remaining_completed_frame_publication_batch_reports) = split_session_step_prefix(
            self.remaining_completed_frame_publication_batch_reports,
            session_step_index,
            |completed_frame_publication_batch_report| {
                completed_frame_publication_batch_report
                    .session_step_index()
                    .unwrap_or(usize::MAX)
            },
        );
        self.remaining_completed_frame_publication_batch_reports = remaining_completed_frame_publication_batch_reports;

        Some(HeadlessGbaLinkedSessionSessionStepView::new(
            applied_program_updates,
            applied_input_updates,
            applied_joybus_mode_updates,
            applied_joybus_host_transfer_updates,
            applied_joybus_packet_updates,
            blocked_joybus_host_work_reports,
            completed_frame_publication_batch_reports,
        ))
    }
}

fn split_session_step_prefix<Item>(
    items: &[Item],
    session_step_index: usize,
    step_index_for_item: impl Fn(&Item) -> usize,
) -> (&[Item], &[Item]) {
    let matching_prefix_count = items.partition_point(|item| step_index_for_item(item) == session_step_index);
    items.split_at(matching_prefix_count)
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

    use super::HeadlessGbaLinkedSessionSessionStepViewIter;
    use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
    use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::{
        HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate,
    };
    use crate::headless_gba_linked_session_applied_joybus_mode_update::{
        HeadlessGbaLinkedSessionAppliedJoybusModeUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate,
    };
    use crate::headless_gba_linked_session_applied_joybus_packet_update::{
        HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate,
    };
    use crate::headless_gba_linked_session_applied_program_update::{
        HeadlessGbaLinkedSessionAppliedProgramClearUpdate, HeadlessGbaLinkedSessionAppliedProgramUpdate,
    };
    use crate::headless_gba_linked_session_driver_reporting::{
        HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport, HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport,
    };
    use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineMediaSnapshot;

    #[test]
    fn session_step_views_group_each_report_type_by_step_and_ignore_pre_run_batches() {
        let session_id = SessionId(500);
        let blocked_step_0 = build_blocked_joybus_host_work_report(session_id, 0, 0, 0x1122_3344);
        let blocked_step_1 = build_blocked_joybus_host_work_report(session_id, 1, 0, 0x5566_7788);
        let pre_run_completed_frame_batch =
            HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport::new(None, build_completed_frame_publications(session_id, 1));
        let step_0_completed_frame_batch =
            HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport::new(Some(0), build_completed_frame_publications(session_id, 2));
        let step_1_completed_frame_batch =
            HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport::new(Some(1), build_completed_frame_publications(session_id, 3));
        let applied_program_updates = [HeadlessGbaLinkedSessionAppliedProgramUpdate::from(
            HeadlessGbaLinkedSessionAppliedProgramClearUpdate::new(
                0,
                0,
                HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
                HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
            ),
        )];
        let applied_input_updates = [HeadlessGbaLinkedSessionAppliedInputUpdate::new(
            1, 0, 0x0001, false,
        )];
        let applied_joybus_mode_updates = [HeadlessGbaLinkedSessionAppliedJoybusModeUpdate::from(
            HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate::new(0, 0, 0x0040, 0x0030),
        )];
        let applied_joybus_host_transfer_updates = [HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate::from(
            HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate::new(1, 0, 0x0040, 0x0038, 0x5566_7788),
        )];
        let applied_joybus_packet_updates = [HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::from(
            HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate::new(
                0,
                0,
                GbaGameBoyPlayerJoybusCommand::Poll,
                GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
            ),
        )];
        let blocked_joybus_host_work_reports = [blocked_step_0, blocked_step_1];
        let completed_frame_publication_batch_reports = [
            pre_run_completed_frame_batch,
            step_0_completed_frame_batch,
            step_1_completed_frame_batch,
        ];
        let session_step_views = HeadlessGbaLinkedSessionSessionStepViewIter::new(
            2,
            &applied_program_updates,
            &applied_input_updates,
            &applied_joybus_mode_updates,
            &applied_joybus_host_transfer_updates,
            &applied_joybus_packet_updates,
            &blocked_joybus_host_work_reports,
            &completed_frame_publication_batch_reports[1..],
        )
        .collect::<Vec<_>>();

        assert_eq!(session_step_views.len(), 2);
        assert_eq!(session_step_views[0].applied_program_updates().len(), 1);
        assert_eq!(session_step_views[0].applied_input_updates().len(), 0);
        assert_eq!(session_step_views[0].applied_joybus_mode_updates().len(), 1);
        assert_eq!(
            session_step_views[0]
                .applied_joybus_host_transfer_updates()
                .len(),
            0
        );
        assert_eq!(session_step_views[0].applied_joybus_packet_updates().len(), 1);
        assert_eq!(session_step_views[0].blocked_joybus_host_work_reports().len(), 1);
        assert_eq!(
            session_step_views[0]
                .completed_frame_publication_batch_reports()
                .len(),
            1
        );
        assert_eq!(session_step_views[0].completed_frame_publication_count(), 2);
        assert_eq!(session_step_views[0].first_frame_index(), Some(0));
        assert_eq!(session_step_views[0].last_frame_index(), Some(0));

        assert_eq!(session_step_views[1].applied_program_updates().len(), 0);
        assert_eq!(session_step_views[1].applied_input_updates().len(), 1);
        assert_eq!(session_step_views[1].applied_joybus_mode_updates().len(), 0);
        assert_eq!(
            session_step_views[1]
                .applied_joybus_host_transfer_updates()
                .len(),
            1
        );
        assert_eq!(session_step_views[1].applied_joybus_packet_updates().len(), 0);
        assert_eq!(session_step_views[1].blocked_joybus_host_work_reports().len(), 1);
        assert_eq!(
            session_step_views[1]
                .completed_frame_publication_batch_reports()
                .len(),
            1
        );
        assert_eq!(session_step_views[1].completed_frame_publication_count(), 3);
        assert_eq!(session_step_views[1].first_frame_index(), Some(0));
        assert_eq!(session_step_views[1].last_frame_index(), Some(0));
    }

    fn build_blocked_joybus_host_work_report(
        session_id: SessionId,
        session_step_index: usize,
        console_index: usize,
        joybus_transmit_data: u32,
    ) -> HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport {
        let console_handle = ConsoleHandle::new(session_id, console_index as u8, ConsoleKind::GameBoyAdvance);
        let transfer_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
            console_handle,
            GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, 0x0040, 0x0038, joybus_transmit_data),
        );

        HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport::new(
            session_step_index,
            GbaLinkedSessionBlockedJoybusHostWorkBatch::new(
                vec![GbaLinkedSessionJoybusHostCommandRequest::from(transfer_request)],
                vec![GbaLinkedSessionServicedJoybusHostCommand::game_boy_player(
                    transfer_request,
                    GbaGameBoyPlayerJoybusResponse::TransferData {
                        transmit_data: joybus_transmit_data,
                        status: 0x38,
                    },
                )],
            ),
        )
    }

    fn build_completed_frame_publications(
        session_id: SessionId,
        completed_frame_publication_count: usize,
    ) -> Vec<GbaLinkedSessionCompletedFramePublication> {
        let console_handle = ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance);

        (0..completed_frame_publication_count)
            .map(|_publication_index| {
                GbaLinkedSessionCompletedFramePublication::new(
                    console_handle,
                    1,
                    GbaMachineCompletedFrame::new(Default::default(), GbaMachineVisibleFrame::default()),
                )
            })
            .collect()
    }
}
