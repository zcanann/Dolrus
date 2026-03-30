use crate::{
    GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionJoybusHostCommandRequest,
    GbaLinkedSessionServicedJoybusHostCommand,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionWaitedJoybusHostWorkBatch {
    completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
    pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
    serviced_joybus_commands: Vec<GbaLinkedSessionServicedJoybusHostCommand>,
}

impl GbaLinkedSessionWaitedJoybusHostWorkBatch {
    pub fn new(
        completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
        pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
        serviced_joybus_commands: Vec<GbaLinkedSessionServicedJoybusHostCommand>,
    ) -> Self {
        Self {
            completed_frame_publications,
            pending_joybus_host_command_requests,
            serviced_joybus_commands,
        }
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        &self.completed_frame_publications
    }

    pub fn pending_joybus_host_command_requests(&self) -> &[GbaLinkedSessionJoybusHostCommandRequest] {
        &self.pending_joybus_host_command_requests
    }

    pub fn serviced_joybus_commands(&self) -> &[GbaLinkedSessionServicedJoybusHostCommand] {
        &self.serviced_joybus_commands
    }

    pub fn into_parts(
        self
    ) -> (
        Vec<GbaLinkedSessionCompletedFramePublication>,
        Vec<GbaLinkedSessionJoybusHostCommandRequest>,
        Vec<GbaLinkedSessionServicedJoybusHostCommand>,
    ) {
        (
            self.completed_frame_publications,
            self.pending_joybus_host_command_requests,
            self.serviced_joybus_commands,
        )
    }

    pub fn into_completed_frame_publications_and_blocked_batch(
        self
    ) -> (Vec<GbaLinkedSessionCompletedFramePublication>, GbaLinkedSessionBlockedJoybusHostWorkBatch) {
        (
            self.completed_frame_publications,
            GbaLinkedSessionBlockedJoybusHostWorkBatch::new(self.pending_joybus_host_command_requests, self.serviced_joybus_commands),
        )
    }
}
