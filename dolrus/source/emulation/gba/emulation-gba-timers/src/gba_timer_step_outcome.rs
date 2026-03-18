use common_errors::DolrusError;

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

    pub fn accumulate_with_trailing_cycles(
        &mut self,
        other: Self,
        trailing_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        for timer_id in GbaTimerId::ALL {
            let summary = &mut self.timer_summaries[timer_id.index()];
            let other_summary = &other.timer_summaries[timer_id.index()];
            summary.overflow_count = summary
                .overflow_count
                .checked_add(other_summary.overflow_count)
                .ok_or_else(|| DolrusError::new("GBA timer step overflow count accumulation overflowed"))?;

            for overflow_post_event_cycle_count in &other_summary.overflow_post_event_cycle_counts {
                let shifted_cycle_count = overflow_post_event_cycle_count
                    .checked_add(trailing_active_cycle_count)
                    .ok_or_else(|| DolrusError::new("GBA timer step post-overflow cycle count accumulation overflowed"))?;
                summary
                    .overflow_post_event_cycle_counts
                    .push(shifted_cycle_count);
            }
        }

        Ok(())
    }
}
