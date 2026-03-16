use crate::{GBA_TIMER_COUNT, GbaTimerId};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct GbaTimerStepSummary {
    overflow_count: u32,
    overflow_post_event_cycle_counts: Vec<u32>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaTimerStepOutcome {
    timer_summaries: [GbaTimerStepSummary; GBA_TIMER_COUNT],
}

impl GbaTimerStepOutcome {
    pub fn any_overflowed(&self) -> bool {
        self.timer_summaries
            .iter()
            .any(|summary| summary.overflow_count != 0)
    }

    pub fn overflow_count(
        &self,
        timer_id: GbaTimerId,
    ) -> u32 {
        self.timer_summaries[timer_id.index()].overflow_count
    }

    pub fn first_overflow_post_event_cycle_count(
        &self,
        timer_id: GbaTimerId,
    ) -> Option<u32> {
        self.overflow_post_event_cycle_count(timer_id, 0)
    }

    pub fn overflow_post_event_cycle_count(
        &self,
        timer_id: GbaTimerId,
        overflow_index: u32,
    ) -> Option<u32> {
        self.timer_summaries[timer_id.index()]
            .overflow_post_event_cycle_counts
            .get(overflow_index as usize)
            .copied()
    }

    pub(crate) fn record_overflow(
        &mut self,
        timer_id: GbaTimerId,
        remaining_cycles_after_overflow: u32,
    ) {
        let summary = &mut self.timer_summaries[timer_id.index()];
        summary.overflow_count += 1;
        summary
            .overflow_post_event_cycle_counts
            .push(remaining_cycles_after_overflow);
    }
}
