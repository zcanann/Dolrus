use common_errors::DolrusError;
use common_types::{ScratchSpan, ScratchVec};

use crate::{GBA_TIMER_COUNT, GbaTimerId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaTimerStepChunk {
    overflow_counts: [u32; GBA_TIMER_COUNT],
    overflow_post_event_cycle_count_spans: [ScratchSpan; GBA_TIMER_COUNT],
}

impl GbaTimerStepChunk {
    pub const fn new(
        overflow_counts: [u32; GBA_TIMER_COUNT],
        overflow_post_event_cycle_count_spans: [ScratchSpan; GBA_TIMER_COUNT],
    ) -> Self {
        Self {
            overflow_counts,
            overflow_post_event_cycle_count_spans,
        }
    }

    pub fn any_overflowed(&self) -> bool {
        self.overflow_counts
            .iter()
            .any(|overflow_count| *overflow_count != 0)
    }

    pub const fn overflow_count(
        self,
        timer_id: GbaTimerId,
    ) -> u32 {
        self.overflow_counts[timer_id.index()]
    }

    pub const fn overflow_post_event_cycle_count_span(
        self,
        timer_id: GbaTimerId,
    ) -> ScratchSpan {
        self.overflow_post_event_cycle_count_spans[timer_id.index()]
    }

    pub fn overflow_post_event_cycle_counts<'a>(
        self,
        timer_overflow_cycle_counts: &'a [u32],
        timer_id: GbaTimerId,
    ) -> &'a [u32] {
        scratch_span_values(timer_overflow_cycle_counts, self.overflow_post_event_cycle_count_span(timer_id))
    }

    pub fn is_eventless(self) -> bool {
        self.overflow_counts
            .iter()
            .all(|overflow_count| *overflow_count == 0)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct GbaTimerStepSummary {
    overflow_count: u32,
    overflow_post_event_cycle_counts: ScratchVec<u32>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaTimerStepOutcome {
    timer_summaries: [GbaTimerStepSummary; GBA_TIMER_COUNT],
}

impl GbaTimerStepOutcome {
    pub fn reset(&mut self) {
        for summary in &mut self.timer_summaries {
            summary.overflow_count = 0;
            summary.overflow_post_event_cycle_counts.reset();
        }
    }

    pub fn from_chunk(
        timer_step_chunk: GbaTimerStepChunk,
        timer_overflow_cycle_counts: &[u32],
    ) -> Self {
        let mut outcome = Self::default();
        for timer_id in GbaTimerId::ALL {
            let summary = &mut outcome.timer_summaries[timer_id.index()];
            summary.overflow_count = timer_step_chunk.overflow_count(timer_id);
            summary
                .overflow_post_event_cycle_counts
                .extend_from_slice(timer_step_chunk.overflow_post_event_cycle_counts(timer_overflow_cycle_counts, timer_id));
        }

        outcome
    }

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
            .as_slice()
            .get(overflow_index as usize)
            .copied()
    }

    pub fn overflow_post_event_cycle_counts(
        &self,
        timer_id: GbaTimerId,
    ) -> &[u32] {
        self.timer_summaries[timer_id.index()]
            .overflow_post_event_cycle_counts
            .as_slice()
    }

    pub fn accumulate_with_trailing_cycles(
        &mut self,
        other: Self,
        trailing_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        for timer_id in GbaTimerId::ALL {
            let other_summary = &other.timer_summaries[timer_id.index()];
            self.accumulate_timer_summary_with_trailing_cycles(
                timer_id,
                other_summary.overflow_count,
                other_summary.overflow_post_event_cycle_counts.as_slice(),
                trailing_active_cycle_count,
            )?;
        }

        Ok(())
    }

    pub fn accumulate_timer_summary_with_trailing_cycles(
        &mut self,
        timer_id: GbaTimerId,
        overflow_count: u32,
        overflow_post_event_cycle_counts: &[u32],
        trailing_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        let summary = &mut self.timer_summaries[timer_id.index()];
        summary.overflow_count = summary
            .overflow_count
            .checked_add(overflow_count)
            .ok_or_else(|| DolrusError::new("GBA timer step overflow count accumulation overflowed"))?;

        for overflow_post_event_cycle_count in overflow_post_event_cycle_counts {
            let shifted_cycle_count = overflow_post_event_cycle_count
                .checked_add(trailing_active_cycle_count)
                .ok_or_else(|| DolrusError::new("GBA timer step post-overflow cycle count accumulation overflowed"))?;
            summary
                .overflow_post_event_cycle_counts
                .push(shifted_cycle_count);
        }

        Ok(())
    }
}

pub fn record_timer_overflow_in_scratch(
    overflow_counts: &mut [u32; GBA_TIMER_COUNT],
    overflow_post_event_cycle_count_scratch: &mut ScratchVec<u32>,
    overflow_post_event_cycle_count_spans: &mut [ScratchSpan; GBA_TIMER_COUNT],
    timer_id: GbaTimerId,
    remaining_cycles_after_overflow: u32,
) {
    overflow_counts[timer_id.index()] += 1;
    let span = &mut overflow_post_event_cycle_count_spans[timer_id.index()];
    if span.len == 0 {
        span.start = overflow_post_event_cycle_count_scratch.as_slice().len();
    }
    span.len += 1;
    overflow_post_event_cycle_count_scratch.push(remaining_cycles_after_overflow);
}

fn scratch_span_values<T>(
    values: &[T],
    span: ScratchSpan,
) -> &[T] {
    &values[span.start..span.start + span.len]
}
