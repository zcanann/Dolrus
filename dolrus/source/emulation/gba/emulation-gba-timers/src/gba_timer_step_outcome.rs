use crate::{GBA_TIMER_COUNT, GbaTimerId};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaTimerStepSummary {
    first_overflow_post_event_cycle_count: Option<u32>,
    overflow_count: u32,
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
        self.timer_summaries[timer_id.index()].first_overflow_post_event_cycle_count
    }

    pub(crate) fn record_overflow(
        &mut self,
        timer_id: GbaTimerId,
        remaining_cycles_after_overflow: u32,
    ) {
        let summary = &mut self.timer_summaries[timer_id.index()];
        summary.overflow_count += 1;
        if summary.first_overflow_post_event_cycle_count.is_none() {
            summary.first_overflow_post_event_cycle_count = Some(remaining_cycles_after_overflow);
        }
    }
}
