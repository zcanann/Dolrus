const GBA_AUDIO_SQUARE_CHANNEL_MAX_LENGTH: u16 = 64;
const GBA_AUDIO_SQUARE_CHANNEL_CONTROL_RATE_MASK: u16 = 0x07FF;
const GBA_AUDIO_SQUARE_CHANNEL_CONTROL_LENGTH_ENABLE_BIT: u16 = 0x4000;
const GBA_AUDIO_SQUARE_CHANNEL_CONTROL_RESTART_BIT: u16 = 0x8000;
const GBA_AUDIO_SQUARE_CHANNEL_DUTY_PATTERN: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 1, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 0],
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaAudioSquareChannelPlaybackState {
    active_status_bit: u8,
    current_volume: u8,
    duty_pattern: u8,
    envelope_increasing: bool,
    envelope_step_time: u8,
    envelope_steps_until_update: Option<u8>,
    initial_volume: u8,
    length_counter: u16,
    length_register_value: u8,
    playing: bool,
    rate: u16,
    stop_on_length_expiration: bool,
}

impl Default for GbaAudioSquareChannelPlaybackState {
    fn default() -> Self {
        Self::new(0)
    }
}

impl GbaAudioSquareChannelPlaybackState {
    pub(crate) const fn new(active_status_bit: u8) -> Self {
        Self {
            active_status_bit,
            current_volume: 0,
            duty_pattern: 0,
            envelope_increasing: false,
            envelope_step_time: 0,
            envelope_steps_until_update: None,
            initial_volume: 0,
            length_counter: 0,
            length_register_value: 0,
            playing: false,
            rate: 0,
            stop_on_length_expiration: false,
        }
    }

    pub(crate) fn apply_control_low(
        &mut self,
        raw_value: u16,
    ) {
        let envelope_was_dead = self.playing && self.envelope_steps_until_update.is_none();
        self.length_register_value = (raw_value & 0x003F) as u8;
        self.length_counter = GBA_AUDIO_SQUARE_CHANNEL_MAX_LENGTH - u16::from(self.length_register_value);
        self.duty_pattern = ((raw_value >> 6) & 0x03) as u8;
        self.envelope_step_time = ((raw_value >> 8) & 0x07) as u8;
        self.envelope_increasing = raw_value & 0x0800 != 0;
        self.initial_volume = ((raw_value >> 12) & 0x0F) as u8;

        if !self.dac_enabled() {
            self.playing = false;
            self.current_volume = 0;
            self.envelope_steps_until_update = None;
            return;
        }

        if self.playing {
            self.synchronize_envelope_state_after_control_low_write(envelope_was_dead);
        }
    }

    pub(crate) fn apply_control_high(
        &mut self,
        raw_value: u16,
        master_enabled: bool,
        immediate_length_clock_on_length_enable: bool,
    ) -> bool {
        self.rate = raw_value & GBA_AUDIO_SQUARE_CHANNEL_CONTROL_RATE_MASK;
        let stop_on_length_expiration = raw_value & GBA_AUDIO_SQUARE_CHANNEL_CONTROL_LENGTH_ENABLE_BIT != 0;

        if !self.stop_on_length_expiration && stop_on_length_expiration && self.length_counter != 0 && immediate_length_clock_on_length_enable {
            self.decrement_length_counter();
        }

        self.stop_on_length_expiration = stop_on_length_expiration;
        let restart_requested = raw_value & GBA_AUDIO_SQUARE_CHANNEL_CONTROL_RESTART_BIT != 0;
        if restart_requested {
            if self.length_counter == 0 {
                self.length_counter = GBA_AUDIO_SQUARE_CHANNEL_MAX_LENGTH;
                if self.stop_on_length_expiration && immediate_length_clock_on_length_enable {
                    self.decrement_length_counter();
                }
            }

            if master_enabled && self.dac_enabled() {
                self.playing = true;
                self.current_volume = self.initial_volume;
                self.envelope_steps_until_update = self.initial_envelope_steps_until_update();
            } else {
                self.playing = false;
                self.current_volume = 0;
                self.envelope_steps_until_update = None;
            }
        } else if !master_enabled {
            self.playing = false;
            self.current_volume = 0;
            self.envelope_steps_until_update = None;
        }

        restart_requested
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::new(self.active_status_bit);
    }

    pub(crate) fn clock_envelope(&mut self) {
        if !self.playing {
            return;
        }

        let Some(envelope_steps_until_update) = self.envelope_steps_until_update else {
            return;
        };
        if envelope_steps_until_update > 1 {
            self.envelope_steps_until_update = Some(envelope_steps_until_update - 1);
            return;
        }

        if self.envelope_increasing {
            if self.current_volume == 0x0F {
                self.envelope_steps_until_update = None;
                return;
            }
            self.current_volume += 1;
        } else {
            if self.current_volume == 0 {
                self.envelope_steps_until_update = None;
                return;
            }
            self.current_volume -= 1;
        }

        if (self.envelope_increasing && self.current_volume == 0x0F) || (!self.envelope_increasing && self.current_volume == 0) {
            self.envelope_steps_until_update = None;
        } else {
            self.envelope_steps_until_update = self.initial_envelope_steps_until_update();
        }
    }

    pub(crate) fn clock_length_counter(&mut self) {
        if self.stop_on_length_expiration && self.length_counter != 0 {
            self.decrement_length_counter();
        }
    }

    pub(crate) const fn active_status_mask(self) -> u8 {
        if self.playing { self.active_status_bit } else { 0 }
    }

    pub(crate) const fn output_sample(
        self,
        duty_step_index: u8,
    ) -> u8 {
        if !self.playing {
            return 0;
        }

        GBA_AUDIO_SQUARE_CHANNEL_DUTY_PATTERN[self.duty_pattern as usize][duty_step_index as usize] * self.current_volume
    }

    pub(crate) fn sample_period_cycle_count(self) -> u32 {
        4 * u32::from(2048 - self.rate)
    }

    pub(crate) const fn control_low_byte(self) -> u8 {
        self.length_register_value | (self.duty_pattern << 6)
    }

    pub(crate) const fn playing(self) -> bool {
        self.playing
    }

    pub(crate) const fn rate(self) -> u16 {
        self.rate
    }

    pub(crate) fn set_rate(
        &mut self,
        rate: u16,
    ) {
        self.rate = rate & GBA_AUDIO_SQUARE_CHANNEL_CONTROL_RATE_MASK;
    }

    pub(crate) fn force_disable(&mut self) {
        self.playing = false;
        self.current_volume = 0;
        self.envelope_steps_until_update = None;
    }

    pub(crate) const fn stop_on_length_expiration(self) -> bool {
        self.stop_on_length_expiration
    }

    #[cfg(test)]
    pub(crate) const fn length_counter(self) -> u16 {
        self.length_counter
    }

    fn decrement_length_counter(&mut self) {
        self.length_counter -= 1;
        if self.length_counter == 0 {
            self.playing = false;
            self.current_volume = 0;
            self.envelope_steps_until_update = None;
        }
    }

    const fn dac_enabled(self) -> bool {
        self.initial_volume != 0 || self.envelope_increasing
    }

    const fn initial_envelope_steps_until_update(self) -> Option<u8> {
        if self.envelope_step_time == 0 { None } else { Some(self.envelope_step_time) }
    }

    fn synchronize_envelope_state_after_control_low_write(
        &mut self,
        envelope_was_dead: bool,
    ) {
        if self.envelope_step_time == 0 || (!self.envelope_increasing && self.current_volume == 0) || (self.envelope_increasing && self.current_volume == 0x0F)
        {
            self.envelope_steps_until_update = None;
        } else if envelope_was_dead {
            self.envelope_steps_until_update = self.initial_envelope_steps_until_update();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GbaAudioSquareChannelPlaybackState;

    #[test]
    fn control_low_write_with_zero_step_time_freezes_an_active_square_envelope() {
        let mut playback_state = GbaAudioSquareChannelPlaybackState::new(0x02);

        playback_state.apply_control_low(0x2100);
        assert!(playback_state.apply_control_high(0x8000, true, false));

        playback_state.clock_envelope();
        assert_eq!(playback_state.current_volume, 1);

        playback_state.apply_control_low(0x1000);
        playback_state.clock_envelope();
        playback_state.clock_envelope();

        assert_eq!(playback_state.current_volume, 1);
        assert_eq!(playback_state.envelope_steps_until_update, None);
    }

    #[test]
    fn control_low_write_rearms_a_dead_square_envelope_when_the_new_direction_can_progress() {
        let mut playback_state = GbaAudioSquareChannelPlaybackState::new(0x02);

        playback_state.apply_control_low(0x1100);
        assert!(playback_state.apply_control_high(0x8000, true, false));

        playback_state.clock_envelope();
        assert_eq!(playback_state.current_volume, 0);
        assert_eq!(playback_state.envelope_steps_until_update, None);

        playback_state.apply_control_low(0x0900);
        assert_eq!(playback_state.envelope_steps_until_update, Some(1));

        playback_state.clock_envelope();

        assert_eq!(playback_state.current_volume, 1);
        assert_eq!(playback_state.envelope_steps_until_update, Some(1));
    }
}
