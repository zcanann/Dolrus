const GBA_AUDIO_SOUND3CNT_LO_ENABLE_BIT: u16 = 0x0080;
const GBA_AUDIO_SOUND3CNT_X_FREQUENCY_MASK: u16 = 0x07FF;
const GBA_AUDIO_SOUND3CNT_X_LENGTH_ENABLE_BIT: u16 = 0x4000;
const GBA_AUDIO_SOUND3CNT_X_RESTART_BIT: u16 = 0x8000;
const GBA_AUDIO_SOUND3_ACTIVE_STATUS_BIT: u8 = 0x04;
const GBA_AUDIO_WAVE_CHANNEL_MAX_LENGTH: u16 = 256;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaAudioWaveChannelPlaybackState {
    enabled: bool,
    length_counter: u16,
    playing: bool,
    rate: u16,
    stop_on_length_expiration: bool,
}

impl GbaAudioWaveChannelPlaybackState {
    pub(crate) fn apply_control_low(
        &mut self,
        raw_value: u16,
    ) {
        self.enabled = raw_value & GBA_AUDIO_SOUND3CNT_LO_ENABLE_BIT != 0;
        if !self.enabled {
            self.playing = false;
        }
    }

    pub(crate) fn apply_control_high(
        &mut self,
        raw_value: u16,
    ) {
        self.length_counter = GBA_AUDIO_WAVE_CHANNEL_MAX_LENGTH - u16::from(raw_value as u8);
    }

    pub(crate) fn apply_control_x(
        &mut self,
        raw_value: u16,
        master_enabled: bool,
        immediate_length_clock_on_length_enable: bool,
    ) {
        self.rate = raw_value & GBA_AUDIO_SOUND3CNT_X_FREQUENCY_MASK;
        let stop_on_length_expiration = raw_value & GBA_AUDIO_SOUND3CNT_X_LENGTH_ENABLE_BIT != 0;

        if !self.stop_on_length_expiration && stop_on_length_expiration && self.length_counter != 0 && immediate_length_clock_on_length_enable {
            self.decrement_length_counter();
        }

        self.stop_on_length_expiration = stop_on_length_expiration;

        if raw_value & GBA_AUDIO_SOUND3CNT_X_RESTART_BIT != 0 {
            if self.length_counter == 0 {
                self.length_counter = GBA_AUDIO_WAVE_CHANNEL_MAX_LENGTH;
                if self.stop_on_length_expiration && immediate_length_clock_on_length_enable {
                    self.decrement_length_counter();
                }
            }
            self.playing = master_enabled && self.enabled;
        } else if !master_enabled {
            self.playing = false;
        }
    }

    pub(crate) const fn restart_requested(
        self,
        raw_value: u16,
    ) -> bool {
        raw_value & GBA_AUDIO_SOUND3CNT_X_RESTART_BIT != 0
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn clock_length_counter(&mut self) {
        if self.stop_on_length_expiration && self.length_counter != 0 {
            self.decrement_length_counter();
        }
    }

    pub(crate) fn active_status_mask(self) -> u8 {
        if self.playing { GBA_AUDIO_SOUND3_ACTIVE_STATUS_BIT } else { 0 }
    }

    pub(crate) fn sample_period_cycle_count(self) -> u32 {
        2 * u32::from(2048 - self.rate)
    }

    #[cfg(test)]
    pub(crate) const fn length_counter(self) -> u16 {
        self.length_counter
    }

    pub(crate) const fn rate(self) -> u16 {
        self.rate
    }

    pub(crate) const fn playing(self) -> bool {
        self.playing
    }

    pub(crate) const fn stop_on_length_expiration(self) -> bool {
        self.stop_on_length_expiration
    }

    fn decrement_length_counter(&mut self) {
        self.length_counter -= 1;
        if self.length_counter == 0 {
            self.playing = false;
        }
    }
}
