use emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication;

use crate::headless_gba_linked_session_completed_frame_counts::{
    earliest_completed_frame_index, latest_completed_frame_index, total_completed_frame_handoff_count,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport {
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

    pub(crate) fn completed_frame_publication_count(&self) -> usize {
        total_completed_frame_handoff_count(&self.completed_frame_publications)
    }

    pub(crate) fn first_frame_index(&self) -> Option<u64> {
        earliest_completed_frame_index(&self.completed_frame_publications)
    }

    pub(crate) fn last_frame_index(&self) -> Option<u64> {
        latest_completed_frame_index(&self.completed_frame_publications)
    }

    pub(crate) fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        &self.completed_frame_publications
    }

    pub(crate) fn discard_completed_frame_publication_prefix(
        &mut self,
        discard_count: usize,
    ) {
        let discard_count = discard_count.min(self.completed_frame_publications.len());
        if discard_count == 0 {
            return;
        }

        self.completed_frame_publications.drain(..discard_count);
    }

    pub const fn session_step_index(&self) -> Option<usize> {
        self.session_step_index
    }
}
