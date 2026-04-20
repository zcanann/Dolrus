use crate::{GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionMachineVec};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionWaitedJoybusHostWorkBatch {
    completed_frame_publications: Box<GbaLinkedSessionMachineVec<GbaLinkedSessionCompletedFramePublication>>,
    blocked_joybus_host_work_batch: GbaLinkedSessionBlockedJoybusHostWorkBatch,
}

impl GbaLinkedSessionWaitedJoybusHostWorkBatch {
    pub fn new(
        completed_frame_publications: GbaLinkedSessionMachineVec<GbaLinkedSessionCompletedFramePublication>,
        blocked_joybus_host_work_batch: GbaLinkedSessionBlockedJoybusHostWorkBatch,
    ) -> Self {
        Self {
            completed_frame_publications: Box::new(completed_frame_publications),
            blocked_joybus_host_work_batch,
        }
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        &self.completed_frame_publications
    }

    pub fn blocked_joybus_host_work_batch(&self) -> &GbaLinkedSessionBlockedJoybusHostWorkBatch {
        &self.blocked_joybus_host_work_batch
    }

    pub fn into_parts(
        self,
    ) -> (
        GbaLinkedSessionMachineVec<GbaLinkedSessionCompletedFramePublication>,
        GbaLinkedSessionBlockedJoybusHostWorkBatch,
    ) {
        (*self.completed_frame_publications, self.blocked_joybus_host_work_batch)
    }
}
