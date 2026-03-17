mod register_write_dispatch;

use common_errors::DolrusError;
use emulation_gba_io::{
    GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET,
    GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GbaIoRegisterBank,
};
use emulation_gba_timers::GbaTimerStepOutcome;

use crate::{
    GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT, GbaAudioBiasControl, GbaAudioDirectSoundChannel, GbaAudioDirectSoundChannelId, GbaAudioDirectSoundControl,
    GbaAudioEnableControl, GbaAudioFrameSequencer, GbaAudioPsgMixControl, GbaAudioStereoSample, GbaAudioTimerStepOutcome, GbaAudioWaveChannelControl,
    GbaAudioWaveChannelPlaybackState, GbaAudioWaveChannelRuntime, GbaAudioWaveRam,
};

const MASTER_AUDIO_DISABLE_CLEARED_REGISTER_OFFSETS: [u16; 11] = [
    GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND1CNT_X_OFFSET,
    GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND3CNT_X_OFFSET,
    GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET,
];
const SOUNDCNT_HI_DIRECT_SOUND_HIGH_BYTE_MASK: u16 = 0xFF00;
const GBA_AUDIO_BIAS_CLAMP_MAX: i32 = 0x03FF;
const GBA_AUDIO_MASTER_OUTPUT_VOLUME: i32 = 0x0100;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaAudioController {
    direct_sound_channels: [GbaAudioDirectSoundChannel; GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT],
    frame_sequencer: GbaAudioFrameSequencer,
    wave_channel_control: GbaAudioWaveChannelControl,
    wave_channel_playback_state: GbaAudioWaveChannelPlaybackState,
    wave_channel_runtime: GbaAudioWaveChannelRuntime,
    wave_ram: GbaAudioWaveRam,
}

impl Default for GbaAudioController {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaAudioController {
    pub fn new() -> Self {
        Self {
            direct_sound_channels: [
                GbaAudioDirectSoundChannel::new(),
                GbaAudioDirectSoundChannel::new(),
            ],
            frame_sequencer: GbaAudioFrameSequencer::new(),
            wave_channel_control: GbaAudioWaveChannelControl::default(),
            wave_channel_playback_state: GbaAudioWaveChannelPlaybackState::default(),
            wave_channel_runtime: GbaAudioWaveChannelRuntime::default(),
            wave_ram: GbaAudioWaveRam::new(),
        }
    }

    pub fn read_bias_control(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaAudioBiasControl, DolrusError> {
        let raw_bias_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET))?;
        Ok(GbaAudioBiasControl::new(raw_bias_control))
    }

    pub fn read_direct_sound_control(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaAudioDirectSoundControl, DolrusError> {
        let raw_direct_sound_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET))?;
        Ok(GbaAudioDirectSoundControl::new(raw_direct_sound_control))
    }

    pub fn read_enable_control(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaAudioEnableControl, DolrusError> {
        let raw_enable_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET))?;
        Ok(GbaAudioEnableControl::new(raw_enable_control))
    }

    pub fn current_mixed_stereo_sample(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaAudioStereoSample, DolrusError> {
        if !self.read_enable_control(register_bank)?.master_enabled() {
            return Ok(GbaAudioStereoSample::default());
        }

        let bias_control = self.read_bias_control(register_bank)?;
        let direct_sound_control = self.read_direct_sound_control(register_bank)?;
        let raw_psg_mix_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET))?;
        let psg_mix_control = GbaAudioPsgMixControl::new(raw_psg_mix_control);
        let (mut left_sample, mut right_sample) = self.current_psg_stereo_sample(psg_mix_control, direct_sound_control);

        for channel_id in GbaAudioDirectSoundChannelId::ALL {
            let mut channel_sample = i32::from(self.direct_sound_channels[channel_id.index()].current_output_sample()) << 2;
            if !direct_sound_control.direct_sound_channel_full_volume(channel_id) {
                channel_sample >>= 1;
            }

            if direct_sound_control.direct_sound_left_enabled(channel_id) {
                left_sample += channel_sample;
            }
            if direct_sound_control.direct_sound_right_enabled(channel_id) {
                right_sample += channel_sample;
            }
        }

        Ok(GbaAudioStereoSample::new(
            apply_output_bias(bias_control, left_sample),
            apply_output_bias(bias_control, right_sample),
        ))
    }

    pub fn sample_timer_overflows(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        timer_step_outcome: &GbaTimerStepOutcome,
    ) -> Result<GbaAudioTimerStepOutcome, DolrusError> {
        if !self.read_enable_control(register_bank)?.master_enabled() {
            return Ok(GbaAudioTimerStepOutcome::default());
        }

        let direct_sound_control = self.read_direct_sound_control(register_bank)?;
        let mut audio_step_outcome = GbaAudioTimerStepOutcome::default();

        for channel_id in GbaAudioDirectSoundChannelId::ALL {
            let timer_id = direct_sound_control.timer_id(channel_id);
            let overflow_count = timer_step_outcome.overflow_count(timer_id);

            for overflow_index in 0..overflow_count {
                let sample_outcome = self.direct_sound_channels[channel_id.index()].consume_sample_byte();
                let sample_post_trigger_cycle_count = timer_step_outcome.overflow_post_event_cycle_count(timer_id, overflow_index);
                audio_step_outcome.record_sample(channel_id, sample_outcome, sample_post_trigger_cycle_count);
            }
        }

        Ok(audio_step_outcome)
    }

    pub fn advance_psg_runtime_cycles(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        elapsed_cycles: u32,
    ) -> Result<(), DolrusError> {
        if elapsed_cycles == 0 || !self.read_enable_control(register_bank)?.master_enabled() {
            return Ok(());
        }

        let mut remaining_cycles = elapsed_cycles;

        while remaining_cycles != 0 {
            let psg_step_cycles = remaining_cycles.min(self.frame_sequencer.cycles_until_next_step());
            self.wave_channel_runtime
                .advance_cycles(psg_step_cycles, self.wave_channel_playback_state, self.wave_channel_control, &self.wave_ram)?;

            if self.frame_sequencer.advance_cycles(psg_step_cycles) {
                self.wave_channel_playback_state.clock_length_counter();
                self.wave_channel_runtime
                    .handle_playback_state_change(self.wave_channel_playback_state);
                self.synchronize_visible_enable_status(register_bank);
            }

            remaining_cycles -= psg_step_cycles;
        }

        Ok(())
    }

    pub fn write_bias_control(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        bias_control_value: u16,
    ) -> Result<GbaAudioBiasControl, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET), bias_control_value)?;
        self.read_bias_control(register_bank)
    }

    pub fn write_direct_sound_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        direct_sound_control_value: u16,
    ) -> Result<GbaAudioDirectSoundControl, DolrusError> {
        let direct_sound_control = GbaAudioDirectSoundControl::new(direct_sound_control_value);
        for channel_id in GbaAudioDirectSoundChannelId::ALL {
            if direct_sound_control.reset_requested(channel_id) {
                self.direct_sound_channels[channel_id.index()].reset_queue();
            }
        }

        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), direct_sound_control_value)?;
        self.read_direct_sound_control(register_bank)
    }

    pub fn write_enable_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        enable_control_value: u16,
    ) -> Result<GbaAudioEnableControl, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), enable_control_value)?;
        let enable_control = self.read_enable_control(register_bank)?;

        if !enable_control.master_enabled() {
            self.frame_sequencer.reset();
            self.wave_channel_control.reset();
            self.wave_channel_playback_state.reset();
            self.wave_channel_runtime.reset();
            clear_master_audio_disable_visible_register_state(register_bank)?;
        }

        self.synchronize_visible_enable_status(register_bank);
        self.synchronize_visible_wave_ram_window(register_bank)?;

        Ok(enable_control)
    }

    pub fn write_fifo_word(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        channel_id: GbaAudioDirectSoundChannelId,
        sample_word: u32,
    ) -> Result<u32, DolrusError> {
        let readback_word = self.direct_sound_channels[channel_id.index()].write_word(sample_word);
        let (lower_register_offset, upper_register_offset) = channel_id.fifo_register_offsets();

        register_bank.write_halfword(u32::from(lower_register_offset), readback_word as u16)?;
        register_bank.write_halfword(u32::from(upper_register_offset), (readback_word >> 16) as u16)?;

        Ok(readback_word)
    }

    pub(crate) fn write_wave_channel_control_low(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET))?;
        self.wave_channel_control
            .apply_control_low(stored_control_value);
        self.wave_channel_playback_state
            .apply_control_low(stored_control_value);
        self.wave_channel_runtime
            .handle_control_low_write(self.wave_channel_playback_state);
        self.synchronize_visible_enable_status(register_bank);
        self.synchronize_visible_wave_ram_window(register_bank)?;

        Ok(stored_control_value)
    }

    pub(crate) fn write_wave_channel_control_high(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET))?;
        self.wave_channel_control
            .apply_control_high(stored_control_value);
        self.wave_channel_playback_state
            .apply_control_high(control_value);

        Ok(stored_control_value)
    }

    pub(crate) fn write_wave_channel_control_x(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET))?;
        let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
        self.wave_channel_playback_state
            .apply_control_x(control_value, master_enabled, self.frame_sequencer.immediate_length_clock_on_length_enable());
        self.wave_channel_runtime
            .handle_control_x_write(control_value, self.wave_channel_playback_state);
        self.synchronize_visible_enable_status(register_bank);

        Ok(stored_control_value)
    }

    pub(crate) fn write_wave_ram_word(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        word_index: usize,
        value: u32,
    ) -> Result<(), DolrusError> {
        let accessible_bank_index = self.visible_wave_ram_bank_index(register_bank)?;
        self.wave_ram
            .write_visible_word(register_bank, accessible_bank_index, word_index, value)
    }

    fn visible_wave_ram_bank_index(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<usize, DolrusError> {
        let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
        Ok(self
            .wave_channel_control
            .accessible_wave_ram_bank_index(master_enabled))
    }

    fn synchronize_visible_wave_ram_window(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> Result<(), DolrusError> {
        let accessible_bank_index = self.visible_wave_ram_bank_index(register_bank)?;
        self.wave_ram
            .synchronize_visible_window(register_bank, accessible_bank_index)
    }

    fn synchronize_visible_enable_status(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) {
        register_bank.set_sound_enable_status_mask(self.wave_channel_playback_state.active_status_mask());
    }

    pub const fn wave_channel_output_sample(&self) -> u8 {
        self.wave_channel_runtime.current_sample()
    }

    #[cfg(test)]
    pub(crate) const fn wave_channel_playback_state(&self) -> GbaAudioWaveChannelPlaybackState {
        self.wave_channel_playback_state
    }

    #[cfg(test)]
    pub(crate) const fn wave_channel_runtime(&self) -> GbaAudioWaveChannelRuntime {
        self.wave_channel_runtime
    }

    fn current_psg_stereo_sample(
        &self,
        psg_mix_control: GbaAudioPsgMixControl,
        direct_sound_control: GbaAudioDirectSoundControl,
    ) -> (i32, i32) {
        let wave_channel_sample = if self.wave_channel_playback_state.playing() {
            i32::from(self.wave_channel_runtime.current_sample())
        } else {
            0
        };
        let mut left_sample = 0;
        let mut right_sample = 0;

        if psg_mix_control.sound3_left_enabled() {
            left_sample += wave_channel_sample;
        }
        if psg_mix_control.sound3_right_enabled() {
            right_sample += wave_channel_sample;
        }

        left_sample <<= 3;
        right_sample <<= 3;
        left_sample *= i32::from(psg_mix_control.left_master_volume()) + 1;
        right_sample *= i32::from(psg_mix_control.right_master_volume()) + 1;

        let psg_master_shift = u32::from(4 - direct_sound_control.psg_master_volume());
        (left_sample >> psg_master_shift, right_sample >> psg_master_shift)
    }
}

fn clear_master_audio_disable_visible_register_state(register_bank: &mut GbaIoRegisterBank) -> Result<(), DolrusError> {
    let preserved_direct_sound_high_byte =
        register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET))? & SOUNDCNT_HI_DIRECT_SOUND_HIGH_BYTE_MASK;

    for register_offset in MASTER_AUDIO_DISABLE_CLEARED_REGISTER_OFFSETS {
        register_bank.write_halfword(u32::from(register_offset), 0)?;
    }

    register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), preserved_direct_sound_high_byte)?;

    Ok(())
}

fn apply_output_bias(
    bias_control: GbaAudioBiasControl,
    sample: i32,
) -> i16 {
    let bias_level = i32::from(bias_control.bias_level());
    let biased_sample = (sample + bias_level).clamp(0, GBA_AUDIO_BIAS_CLAMP_MAX);
    let centered_sample = biased_sample - bias_level;
    let scaled_sample = ((centered_sample * GBA_AUDIO_MASTER_OUTPUT_VOLUME) * 3) >> 4;

    scaled_sample.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}
