use emulation_session_orchestrator::{GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionCompletedFramePublication};

use super::{HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport, HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport};
use crate::headless_gba_linked_session_completed_frame_counts::total_completed_frame_handoff_count;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct HeadlessGbaLinkedSessionRunReport {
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

    pub(crate) fn record_blocked_joybus_host_work_batch(
        &mut self,
        session_step_index: usize,
        blocked_batch: GbaLinkedSessionBlockedJoybusHostWorkBatch,
    ) {
        self.blocked_joybus_host_work_reports
            .push(HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport::new(session_step_index, blocked_batch));
    }

    pub(crate) fn record_session_step(&mut self) {
        self.session_step_count += 1;
    }

    pub(crate) fn discard_pre_run_completed_frame_publications(&mut self) {
        if self.session_step_count != 0 {
            return;
        }

        self.discard_completed_frame_publications();
    }

    pub(crate) fn discard_completed_frame_publications(&mut self) {
        self.completed_frame_publication_batch_reports.clear();
        self.completed_frame_publications.clear();
    }

    pub(crate) fn blocked_joybus_host_work_reports(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport] {
        &self.blocked_joybus_host_work_reports
    }

    pub(crate) fn completed_frame_publication_batch_reports(&self) -> &[HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport] {
        &self.completed_frame_publication_batch_reports
    }

    pub(crate) fn completed_frame_publication_count(&self) -> usize {
        total_completed_frame_handoff_count(&self.completed_frame_publications)
    }

    pub(crate) fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        &self.completed_frame_publications
    }

    pub(crate) const fn session_step_count(&self) -> usize {
        self.session_step_count
    }
}
