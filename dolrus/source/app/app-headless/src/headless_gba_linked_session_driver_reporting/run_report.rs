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

    pub(crate) fn discard_completed_frame_publication_prefix(
        &mut self,
        discard_count: usize,
    ) {
        let discard_count = discard_count.min(self.completed_frame_publications.len());
        if discard_count == 0 {
            return;
        }

        self.completed_frame_publications.drain(..discard_count);

        let mut remaining_discard_count = discard_count;
        let mut retained_batch_reports = Vec::with_capacity(self.completed_frame_publication_batch_reports.len());

        for mut batch_report in self.completed_frame_publication_batch_reports.drain(..) {
            if remaining_discard_count == 0 {
                retained_batch_reports.push(batch_report);
                continue;
            }

            let batch_publication_count = batch_report.completed_frame_publications().len();
            if remaining_discard_count >= batch_publication_count {
                remaining_discard_count -= batch_publication_count;
                continue;
            }

            batch_report.discard_completed_frame_publication_prefix(remaining_discard_count);
            remaining_discard_count = 0;
            retained_batch_reports.push(batch_report);
        }

        self.completed_frame_publication_batch_reports = retained_batch_reports;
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
