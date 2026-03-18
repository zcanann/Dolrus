const GBA_AUDIO_NOISE_CHANNEL_CONTROL_LENGTH_ENABLE_BIT: u16 = 0x4000;
const GBA_AUDIO_NOISE_CHANNEL_CONTROL_RESTART_BIT: u16 = 0x8000;
const GBA_AUDIO_NOISE_CHANNEL_MAX_LENGTH: u16 = 64;
const GBA_AUDIO_SOUND4_ACTIVE_STATUS_BIT: u8 = 0x08;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaAudioNoiseChannelPlaybackState {
    current_volume: u8,
    dividing_ratio: u8,
    envelope_increasing: bool,
    envelope_step_time: u8,
    envelope_steps_until_update: Option<u8>,
    initial_volume: u8,
    length_counter: u16,
    length_register_value: u8,
    playing: bool,
    seven_bit_counter_mode: bool,
    shift_clock_frequency: u8,
    stop_on_length_expiration: bool,
}

impl GbaAudioNoiseChannelPlaybackState {
    pub(crate) fn apply_control_low(
        &mut self,
        raw_value: u16,
    ) {
        let envelope_was_dead = self.playing && self.envelope_steps_until_update.is_none();
        self.length_register_value = (raw_value & 0x003F) as u8;
        self.length_counter = GBA_AUDIO_NOISE_CHANNEL_MAX_LENGTH - u16::from(self.length_register_value);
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
        self.dividing_ratio = (raw_value & 0x0007) as u8;
        self.seven_bit_counter_mode = raw_value & 0x0008 != 0;
        self.shift_clock_frequency = ((raw_value >> 4) & 0x0F) as u8;
        let stop_on_length_expiration = raw_value & GBA_AUDIO_NOISE_CHANNEL_CONTROL_LENGTH_ENABLE_BIT != 0;

        if !self.stop_on_length_expiration && stop_on_length_expiration && self.length_counter != 0 && immediate_length_clock_on_length_enable {
            self.decrement_length_counter();
        }

        self.stop_on_length_expiration = stop_on_length_expiration;
        let restart_requested = raw_value & GBA_AUDIO_NOISE_CHANNEL_CONTROL_RESTART_BIT != 0;

        if restart_requested {
            if self.length_counter == 0 {
                self.length_counter = GBA_AUDIO_NOISE_CHANNEL_MAX_LENGTH;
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
        *self = Self::default();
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
        if self.playing { GBA_AUDIO_SOUND4_ACTIVE_STATUS_BIT } else { 0 }
    }

    pub(crate) const fn output_sample(
        self,
        lfsr_output_high: bool,
    ) -> u8 {
        if self.playing && lfsr_output_high { self.current_volume } else { 0 }
    }

    pub(crate) fn sample_period_cycle_count(self) -> u32 {
        let divisor = if self.dividing_ratio == 0 { 8 } else { 16 * u32::from(self.dividing_ratio) };

        divisor << self.shift_clock_frequency
    }

    pub(crate) const fn control_low_high_byte(self) -> u8 {
        (self.initial_volume << 4) | ((if self.envelope_increasing { 1 } else { 0 }) << 3) | self.envelope_step_time
    }

    pub(crate) const fn control_high_low_byte(self) -> u8 {
        self.dividing_ratio | ((if self.seven_bit_counter_mode { 1 } else { 0 }) << 3) | (self.shift_clock_frequency << 4)
    }

    pub(crate) const fn lfsr_feedback_mask(self) -> u16 {
        if self.seven_bit_counter_mode { 0x4040 } else { 0x4000 }
    }

    pub(crate) const fn length_register_value(self) -> u8 {
        self.length_register_value
    }

    pub(crate) const fn playing(self) -> bool {
        self.playing
    }

    pub(crate) const fn stop_on_length_expiration(self) -> bool {
        self.stop_on_length_expiration
    }

    #[cfg(test)]
    pub(crate) const fn current_volume(self) -> u8 {
        self.current_volume
    }

    #[cfg(test)]
    pub(crate) const fn dividing_ratio(self) -> u8 {
        self.dividing_ratio
    }

    #[cfg(test)]
    pub(crate) const fn length_counter(self) -> u16 {
        self.length_counter
    }

    #[cfg(test)]
    pub(crate) const fn seven_bit_counter_mode(self) -> bool {
        self.seven_bit_counter_mode
    }

    #[cfg(test)]
    pub(crate) const fn shift_clock_frequency(self) -> u8 {
        self.shift_clock_frequency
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
    use super::GbaAudioNoiseChannelPlaybackState;

    #[test]
    fn control_low_write_with_zero_step_time_freezes_an_active_noise_envelope() {
        let mut playback_state = GbaAudioNoiseChannelPlaybackState::default();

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
    fn control_low_write_rearms_a_dead_noise_envelope_when_the_new_direction_can_progress() {
        let mut playback_state = GbaAudioNoiseChannelPlaybackState::default();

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
