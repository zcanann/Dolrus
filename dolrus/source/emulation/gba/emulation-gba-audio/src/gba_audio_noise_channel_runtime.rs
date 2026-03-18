use crate::GbaAudioNoiseChannelPlaybackState;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaAudioNoiseChannelRuntime {
    current_lfsr_output_high: bool,
    current_sample: u8,
    cycles_until_next_noise_step: Option<u32>,
    lfsr: u16,
}

impl GbaAudioNoiseChannelRuntime {
    pub(crate) fn handle_control_low_write(
        &mut self,
        playback_state: GbaAudioNoiseChannelPlaybackState,
    ) {
        self.handle_playback_state_change(playback_state);
    }

    pub(crate) fn handle_control_high_write(
        &mut self,
        playback_state: GbaAudioNoiseChannelPlaybackState,
        restart_requested: bool,
    ) {
        if !playback_state.playing() {
            self.handle_playback_state_change(playback_state);
            return;
        }

        if restart_requested {
            self.current_lfsr_output_high = false;
            self.current_sample = 0;
            self.cycles_until_next_noise_step = Some(playback_state.sample_period_cycle_count());
            self.lfsr = 0;
            return;
        }

        self.handle_playback_state_change(playback_state);
    }

    pub(crate) fn handle_playback_state_change(
        &mut self,
        playback_state: GbaAudioNoiseChannelPlaybackState,
    ) {
        if !playback_state.playing() {
            self.current_lfsr_output_high = false;
            self.current_sample = 0;
            self.cycles_until_next_noise_step = None;
            return;
        }

        self.current_sample = playback_state.output_sample(self.current_lfsr_output_high);
        if self.cycles_until_next_noise_step.is_none() {
            self.cycles_until_next_noise_step = Some(playback_state.sample_period_cycle_count());
        }
    }

    pub(crate) fn advance_cycles(
        &mut self,
        elapsed_cycles: u32,
        playback_state: GbaAudioNoiseChannelPlaybackState,
    ) {
        if elapsed_cycles == 0 || !playback_state.playing() {
            return;
        }

        let mut remaining_cycles = elapsed_cycles;
        let sample_period_cycle_count = playback_state.sample_period_cycle_count();

        while let Some(cycles_until_next_noise_step) = self.cycles_until_next_noise_step {
            if remaining_cycles < cycles_until_next_noise_step {
                self.cycles_until_next_noise_step = Some(cycles_until_next_noise_step - remaining_cycles);
                break;
            }

            remaining_cycles -= cycles_until_next_noise_step;
            self.current_lfsr_output_high = self.step_lfsr(playback_state.lfsr_feedback_mask());
            self.current_sample = playback_state.output_sample(self.current_lfsr_output_high);
            self.cycles_until_next_noise_step = Some(sample_period_cycle_count);
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) const fn current_sample(self) -> u8 {
        self.current_sample
    }

    #[cfg(test)]
    pub(crate) const fn cycles_until_next_noise_step(self) -> Option<u32> {
        self.cycles_until_next_noise_step
    }

    fn step_lfsr(
        &mut self,
        feedback_mask: u16,
    ) -> bool {
        let next_output_high = ((self.lfsr ^ (self.lfsr >> 1) ^ 1) & 0x01) != 0;
        self.lfsr >>= 1;
        if next_output_high {
            self.lfsr |= feedback_mask;
        } else {
            self.lfsr &= !feedback_mask;
        }

        next_output_high
    }
}
