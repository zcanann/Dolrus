use common_types::{clock_ticks::ClockTicks, frame_index::FrameIndex};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeterministicExecutionMode {
    Continuous,
    FrameStep,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeterministicStep {
    pub frame_index: FrameIndex,
    pub clock_ticks: ClockTicks,
}

impl DeterministicStep {
    pub fn new(
        frame_index: FrameIndex,
        clock_ticks: ClockTicks,
    ) -> Self {
        Self { frame_index, clock_ticks }
    }
}

#[cfg(test)]
mod tests {
    use common_types::{clock_ticks::ClockTicks, frame_index::FrameIndex};

    use super::DeterministicStep;

    #[test]
    fn stores_frame_and_tick_position() {
        let deterministic_step = DeterministicStep::new(FrameIndex(3), ClockTicks(128));

        assert_eq!(deterministic_step.frame_index, FrameIndex(3));
        assert_eq!(deterministic_step.clock_ticks, ClockTicks(128));
    }
}
