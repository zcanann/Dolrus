use crate::{GBA_TIMER_COUNT, GbaTimerId};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaTimerStepOutcome {
    overflow_counts: [u32; GBA_TIMER_COUNT],
}

impl GbaTimerStepOutcome {
    pub fn any_overflowed(&self) -> bool {
        self.overflow_counts
            .iter()
            .any(|overflow_count| *overflow_count != 0)
    }

    pub fn overflow_count(
        &self,
        timer_id: GbaTimerId,
    ) -> u32 {
        self.overflow_counts[timer_id.index()]
    }

    pub(crate) fn record_overflow(
        &mut self,
        timer_id: GbaTimerId,
    ) {
        self.overflow_counts[timer_id.index()] += 1;
    }
}
