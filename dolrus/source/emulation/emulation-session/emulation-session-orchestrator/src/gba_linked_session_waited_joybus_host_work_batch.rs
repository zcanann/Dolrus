use crate::{
    GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionJoybusHostCommandRequest,
    GbaLinkedSessionServicedJoybusHostCommand,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionWaitedJoybusHostWorkBatch {
    completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
    blocked_joybus_host_work_batch: GbaLinkedSessionBlockedJoybusHostWorkBatch,
}

impl GbaLinkedSessionWaitedJoybusHostWorkBatch {
    pub fn new(
        completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
        blocked_joybus_host_work_batch: GbaLinkedSessionBlockedJoybusHostWorkBatch,
    ) -> Self {
        Self {
            completed_frame_publications,
            blocked_joybus_host_work_batch,
        }
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        &self.completed_frame_publications
    }

    pub fn blocked_joybus_host_work_batch(&self) -> &GbaLinkedSessionBlockedJoybusHostWorkBatch {
        &self.blocked_joybus_host_work_batch
    }

    pub fn pending_joybus_host_command_requests(&self) -> &[GbaLinkedSessionJoybusHostCommandRequest] {
        self.blocked_joybus_host_work_batch
            .pending_joybus_host_command_requests()
    }

    pub fn serviced_joybus_commands(&self) -> &[GbaLinkedSessionServicedJoybusHostCommand] {
        self.blocked_joybus_host_work_batch.serviced_joybus_commands()
    }

    pub fn into_parts(self) -> (Vec<GbaLinkedSessionCompletedFramePublication>, GbaLinkedSessionBlockedJoybusHostWorkBatch) {
        (self.completed_frame_publications, self.blocked_joybus_host_work_batch)
    }
}
