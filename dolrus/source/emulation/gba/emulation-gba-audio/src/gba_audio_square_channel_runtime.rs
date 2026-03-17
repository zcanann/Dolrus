use crate::GbaAudioSquareChannelPlaybackState;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaAudioSquareChannelRuntime {
    current_duty_step_index: u8,
    current_sample: u8,
    cycles_until_next_duty_step: Option<u32>,
}

impl GbaAudioSquareChannelRuntime {
    pub(crate) fn handle_control_low_write(
        &mut self,
        playback_state: GbaAudioSquareChannelPlaybackState,
    ) {
        self.handle_playback_state_change(playback_state);
    }

    pub(crate) fn handle_control_high_write(
        &mut self,
        playback_state: GbaAudioSquareChannelPlaybackState,
        restart_requested: bool,
    ) {
        if !playback_state.playing() {
            self.handle_playback_state_change(playback_state);
            return;
        }

        if restart_requested {
            self.current_duty_step_index = 0;
            self.current_sample = playback_state.output_sample(self.current_duty_step_index);
            self.cycles_until_next_duty_step = Some(playback_state.sample_period_cycle_count());
            return;
        }

        self.handle_playback_state_change(playback_state);
    }

    pub(crate) fn handle_playback_state_change(
        &mut self,
        playback_state: GbaAudioSquareChannelPlaybackState,
    ) {
        if !playback_state.playing() {
            self.current_sample = 0;
            self.cycles_until_next_duty_step = None;
            return;
        }

        self.current_sample = playback_state.output_sample(self.current_duty_step_index);
        if self.cycles_until_next_duty_step.is_none() {
            self.cycles_until_next_duty_step = Some(playback_state.sample_period_cycle_count());
        }
    }

    pub(crate) fn advance_cycles(
        &mut self,
        elapsed_cycles: u32,
        playback_state: GbaAudioSquareChannelPlaybackState,
    ) {
        if elapsed_cycles == 0 || !playback_state.playing() {
            return;
        }

        let mut remaining_cycles = elapsed_cycles;
        let sample_period_cycle_count = playback_state.sample_period_cycle_count();

        while let Some(cycles_until_next_duty_step) = self.cycles_until_next_duty_step {
            if remaining_cycles < cycles_until_next_duty_step {
                self.cycles_until_next_duty_step = Some(cycles_until_next_duty_step - remaining_cycles);
                break;
            }

            remaining_cycles -= cycles_until_next_duty_step;
            self.current_duty_step_index = (self.current_duty_step_index + 1) & 0x07;
            self.current_sample = playback_state.output_sample(self.current_duty_step_index);
            self.cycles_until_next_duty_step = Some(sample_period_cycle_count);
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) const fn current_sample(self) -> u8 {
        self.current_sample
    }

    #[cfg(test)]
    pub(crate) const fn current_duty_step_index(self) -> u8 {
        self.current_duty_step_index
    }
}
