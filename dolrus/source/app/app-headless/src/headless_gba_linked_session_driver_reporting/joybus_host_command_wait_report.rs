use emulation_session_orchestrator::GbaLinkedSessionWaitedJoybusHostWorkBatch;

use super::HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest;
use crate::headless_gba_linked_session_completed_frame_counts::total_completed_frame_handoff_count;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct HeadlessGbaLinkedSessionJoybusHostCommandWaitReport {
    waited_batch: GbaLinkedSessionWaitedJoybusHostWorkBatch,
}

impl HeadlessGbaLinkedSessionJoybusHostCommandWaitReport {
    pub(crate) fn new(waited_batch: GbaLinkedSessionWaitedJoybusHostWorkBatch) -> Self {
        Self { waited_batch }
    }

    #[cfg(test)]
    pub(crate) fn completed_frame_publication_count(&self) -> usize {
        total_completed_frame_handoff_count(self.waited_batch.completed_frame_publications())
    }

    pub(crate) fn pending_joybus_host_command_request_count(&self) -> usize {
        self.waited_batch
            .blocked_joybus_host_work_batch()
            .pending_joybus_host_command_requests()
            .len()
    }

    pub(crate) fn pending_joybus_host_command_requests(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest] {
        self.waited_batch
            .blocked_joybus_host_work_batch()
            .pending_joybus_host_command_requests()
    }
}
