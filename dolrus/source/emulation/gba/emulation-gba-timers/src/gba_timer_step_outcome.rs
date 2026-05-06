use crate::{GBA_TIMER_COUNT, GbaTimerId};
use common_types::{ScratchSpan, ScratchVec};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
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
        span.start = overflow_post_event_cycle_count_scratch.len();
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
