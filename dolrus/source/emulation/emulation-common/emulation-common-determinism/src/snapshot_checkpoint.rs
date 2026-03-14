use common_determinism::deterministic_step::DeterministicStep;
use common_types::clock_ticks::ClockTicks;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SnapshotCheckpoint {
    pub deterministic_step: DeterministicStep,
    pub scheduler_tick: ClockTicks,
}

impl SnapshotCheckpoint {
    pub fn new(
        deterministic_step: DeterministicStep,
        scheduler_tick: ClockTicks,
    ) -> Self {
        Self {
            deterministic_step,
            scheduler_tick,
        }
    }
}

#[cfg(test)]
mod tests {
    use common_determinism::deterministic_step::DeterministicStep;
    use common_types::{clock_ticks::ClockTicks, frame_index::FrameIndex};

    use super::SnapshotCheckpoint;

    #[test]
    fn stores_timing_anchor() {
        let snapshot_checkpoint = SnapshotCheckpoint::new(DeterministicStep::new(FrameIndex(9), ClockTicks(144)), ClockTicks(288));

        assert_eq!(snapshot_checkpoint.scheduler_tick, ClockTicks(288));
        assert_eq!(snapshot_checkpoint.deterministic_step, DeterministicStep::new(FrameIndex(9), ClockTicks(144)));
    }
}
