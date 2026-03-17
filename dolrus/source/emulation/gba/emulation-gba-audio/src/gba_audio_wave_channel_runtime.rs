use common_errors::DolrusError;

use crate::{GbaAudioWaveChannelControl, GbaAudioWaveChannelPlaybackState, GbaAudioWaveRam};

const GBA_AUDIO_WAVE_CHANNEL_RESTART_DELAY_CYCLES: u32 = 6;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaAudioWaveChannelRuntime {
    current_sample: u8,
    cycles_until_next_sample_advance: Option<u32>,
    next_sample_index: u8,
}

impl GbaAudioWaveChannelRuntime {
    pub(crate) fn handle_control_low_write(
        &mut self,
        playback_state: GbaAudioWaveChannelPlaybackState,
    ) {
        self.handle_playback_state_change(playback_state);
    }

    pub(crate) fn handle_control_x_write(
        &mut self,
        raw_value: u16,
        playback_state: GbaAudioWaveChannelPlaybackState,
    ) {
        if !playback_state.playing() {
            self.handle_playback_state_change(playback_state);
            return;
        }

        if playback_state.restart_requested(raw_value) {
            self.current_sample = 0;
            self.next_sample_index = 0;
        }

        self.cycles_until_next_sample_advance = Some(playback_state.restart_delay_cycle_count());
    }

    pub(crate) fn handle_playback_state_change(
        &mut self,
        playback_state: GbaAudioWaveChannelPlaybackState,
    ) {
        if !playback_state.playing() {
            self.current_sample = 0;
            self.cycles_until_next_sample_advance = None;
        }
    }

    pub(crate) fn advance_cycles(
        &mut self,
        elapsed_cycles: u32,
        playback_state: GbaAudioWaveChannelPlaybackState,
        wave_channel_control: GbaAudioWaveChannelControl,
        wave_ram: &GbaAudioWaveRam,
    ) -> Result<(), DolrusError> {
        if elapsed_cycles == 0 || !playback_state.playing() {
            return Ok(());
        }

        let mut remaining_cycles = elapsed_cycles;
        let sample_period_cycle_count = playback_state.sample_period_cycle_count();

        while let Some(cycles_until_next_sample_advance) = self.cycles_until_next_sample_advance {
            if remaining_cycles < cycles_until_next_sample_advance {
                self.cycles_until_next_sample_advance = Some(cycles_until_next_sample_advance - remaining_cycles);
                break;
            }

            remaining_cycles -= cycles_until_next_sample_advance;
            self.current_sample = wave_channel_control.output_sample(wave_ram, self.next_sample_index)?;
            self.next_sample_index = wave_channel_control.advance_sample_index(self.next_sample_index);
            self.cycles_until_next_sample_advance = Some(sample_period_cycle_count);
        }

        Ok(())
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) const fn current_sample(self) -> u8 {
        self.current_sample
    }

    #[cfg(test)]
    pub(crate) const fn cycles_until_next_sample_advance(self) -> Option<u32> {
        self.cycles_until_next_sample_advance
    }

    #[cfg(test)]
    pub(crate) const fn next_sample_index(self) -> u8 {
        self.next_sample_index
    }
}

impl GbaAudioWaveChannelPlaybackState {
    pub(crate) fn restart_delay_cycle_count(self) -> u32 {
        GBA_AUDIO_WAVE_CHANNEL_RESTART_DELAY_CYCLES + self.sample_period_cycle_count()
    }
}
