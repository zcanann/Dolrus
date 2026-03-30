use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate;
use crate::headless_gba_linked_session_applied_joybus_mode_update::HeadlessGbaLinkedSessionAppliedJoybusModeUpdate;
use crate::headless_gba_linked_session_applied_joybus_packet_update::HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate;
use crate::headless_gba_linked_session_applied_program_update::HeadlessGbaLinkedSessionAppliedProgramUpdate;
use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport, HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionSessionStepTimelineView<'a> {
    applied_program_updates: &'a [HeadlessGbaLinkedSessionAppliedProgramUpdate],
    applied_input_updates: &'a [HeadlessGbaLinkedSessionAppliedInputUpdate],
    applied_joybus_mode_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusModeUpdate],
    applied_joybus_host_transfer_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate],
    applied_joybus_packet_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate],
    blocked_joybus_host_work_reports: &'a [HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport],
    completed_frame_publication_batch_reports: &'a [HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport],
    session_step_index: usize,
}

impl<'a> HeadlessGbaLinkedSessionSessionStepTimelineView<'a> {
    pub(crate) const fn new(
        session_step_index: usize,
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
            session_step_index,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub fn applied_program_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedProgramUpdate] {
        self.applied_program_updates
    }

    pub fn applied_input_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedInputUpdate] {
        self.applied_input_updates
    }

    pub fn applied_joybus_mode_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedJoybusModeUpdate] {
        self.applied_joybus_mode_updates
    }

    pub fn applied_joybus_host_transfer_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate] {
        self.applied_joybus_host_transfer_updates
    }

    pub fn applied_joybus_packet_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate] {
        self.applied_joybus_packet_updates
    }

    pub fn blocked_joybus_host_work_reports(&self) -> &'a [HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport] {
        self.blocked_joybus_host_work_reports
    }

    pub fn completed_frame_publication_batch_reports(&self) -> &'a [HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport] {
        self.completed_frame_publication_batch_reports
    }
}
