const GBA_AUDIO_FRAME_SEQUENCER_STEP_CYCLE_COUNT: u32 = 32_768;
const GBA_AUDIO_FRAME_SEQUENCER_STEP_MASK: u8 = 0x07;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaAudioFrameSequencerStep {
    current_step: u8,
    step_advanced: bool,
}

impl GbaAudioFrameSequencerStep {
    pub(crate) const fn envelope_clock(self) -> bool {
        self.step_advanced && self.current_step == GBA_AUDIO_FRAME_SEQUENCER_STEP_MASK
    }

    pub(crate) const fn length_clock(self) -> bool {
        self.step_advanced && self.current_step & 0x1 == 0
    }

    pub(crate) const fn sweep_clock(self) -> bool {
        self.step_advanced && matches!(self.current_step, 2 | 6)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaAudioFrameSequencer {
    current_step: u8,
    cycles_until_next_step: u32,
}

impl Default for GbaAudioFrameSequencer {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaAudioFrameSequencer {
    pub(crate) const fn new() -> Self {
        Self {
            current_step: GBA_AUDIO_FRAME_SEQUENCER_STEP_MASK,
            cycles_until_next_step: GBA_AUDIO_FRAME_SEQUENCER_STEP_CYCLE_COUNT,
        }
    }

    pub(crate) fn advance_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) -> GbaAudioFrameSequencerStep {
        if elapsed_cycles == 0 {
            return GbaAudioFrameSequencerStep::default();
        }

        if elapsed_cycles < self.cycles_until_next_step {
            self.cycles_until_next_step -= elapsed_cycles;
            return GbaAudioFrameSequencerStep::default();
        }

        self.current_step = (self.current_step + 1) & GBA_AUDIO_FRAME_SEQUENCER_STEP_MASK;
        self.cycles_until_next_step = GBA_AUDIO_FRAME_SEQUENCER_STEP_CYCLE_COUNT;

        GbaAudioFrameSequencerStep {
            current_step: self.current_step,
            step_advanced: true,
        }
    }

    pub(crate) const fn cycles_until_next_step(self) -> u32 {
        self.cycles_until_next_step
    }

    pub(crate) const fn immediate_length_clock_on_length_enable(self) -> bool {
        self.current_step & 0x1 == 0
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::new();
    }
}
