use crate::{GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionJoybusHostCommandRequest};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionJoybusHostCommandWaitOutcome {
    completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
    pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
}

impl GbaLinkedSessionJoybusHostCommandWaitOutcome {
    pub fn new(
        completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
        pending_joybus_host_command_requests: Vec<GbaLinkedSessionJoybusHostCommandRequest>,
    ) -> Self {
        Self {
            completed_frame_publications,
            pending_joybus_host_command_requests,
        }
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        &self.completed_frame_publications
    }

    pub fn pending_joybus_host_command_requests(&self) -> &[GbaLinkedSessionJoybusHostCommandRequest] {
        &self.pending_joybus_host_command_requests
    }

    pub fn into_parts(self) -> (Vec<GbaLinkedSessionCompletedFramePublication>, Vec<GbaLinkedSessionJoybusHostCommandRequest>) {
        (self.completed_frame_publications, self.pending_joybus_host_command_requests)
    }
}
