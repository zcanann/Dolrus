use crate::GbaAudioSquareChannelPlaybackState;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaAudioSquareChannelSweepState {
    direction_decreasing: bool,
    enabled: bool,
    occurred: bool,
    period_step_count: u8,
    shift_count: u8,
    shadow_rate: u16,
    steps_until_clock: u8,
}

impl GbaAudioSquareChannelSweepState {
    pub(crate) fn apply_control(
        &mut self,
        raw_value: u16,
        playback_state: &mut GbaAudioSquareChannelPlaybackState,
    ) {
        let previous_direction_decreasing = self.direction_decreasing;

        self.shift_count = (raw_value & 0x0007) as u8;
        self.direction_decreasing = raw_value & 0x0008 != 0;
        self.period_step_count = ((raw_value >> 4) & 0x07) as u8;

        if self.occurred && previous_direction_decreasing && !self.direction_decreasing {
            playback_state.force_disable();
        }

        self.occurred = false;
    }

    pub(crate) fn handle_restart(
        &mut self,
        playback_state: &mut GbaAudioSquareChannelPlaybackState,
    ) {
        self.shadow_rate = playback_state.rate();
        self.steps_until_clock = self.effective_period_step_count();
        self.enabled = self.steps_until_clock != 8 || self.shift_count != 0;
        self.occurred = false;

        if !playback_state.playing() || self.shift_count == 0 {
            return;
        }

        if self.calculate_swept_rate(self.shadow_rate).is_none() {
            self.enabled = false;
            playback_state.force_disable();
            return;
        }

        self.occurred = true;
    }

    pub(crate) fn clock(
        &mut self,
        playback_state: &mut GbaAudioSquareChannelPlaybackState,
    ) {
        if !self.enabled || !playback_state.playing() {
            return;
        }

        if self.steps_until_clock > 1 {
            self.steps_until_clock -= 1;
            return;
        }

        let Some(next_rate) = self.calculate_swept_rate(self.shadow_rate) else {
            self.enabled = false;
            playback_state.force_disable();
            self.steps_until_clock = self.effective_period_step_count();
            return;
        };

        playback_state.set_rate(next_rate);
        self.shadow_rate = next_rate;
        self.occurred = true;
        self.steps_until_clock = self.effective_period_step_count();

        if !self.direction_decreasing && self.shift_count != 0 && self.calculate_swept_rate(self.shadow_rate).is_none() {
            self.enabled = false;
            playback_state.force_disable();
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    #[cfg(test)]
    pub(crate) const fn occurred(self) -> bool {
        self.occurred
    }

    fn calculate_swept_rate(
        self,
        source_rate: u16,
    ) -> Option<u16> {
        let rate_delta = source_rate >> self.shift_count;

        if self.direction_decreasing {
            Some(source_rate.saturating_sub(rate_delta))
        } else {
            let next_rate = source_rate + rate_delta;
            (next_rate < 2048).then_some(next_rate)
        }
    }

    const fn effective_period_step_count(self) -> u8 {
        if self.period_step_count == 0 { 8 } else { self.period_step_count }
    }
}
