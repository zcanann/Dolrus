use common_errors::DolrusError;
use emulation_gba_io::{GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GbaIoRegisterBank};
use emulation_gba_timers::GbaTimerStepOutcome;

use crate::{
    GbaAudioBiasControl, GbaAudioDirectSoundChannelId, GbaAudioDirectSoundControl, GbaAudioPsgMixControl, GbaAudioStereoSample, GbaAudioTimerStepOutcome,
};

use super::GbaAudioController;

const GBA_AUDIO_BIAS_CLAMP_MAX: i32 = 0x03FF;
const GBA_AUDIO_MASTER_OUTPUT_VOLUME: i32 = 0x0100;
const GBA_AUDIO_SAMPLE_FRAME_CYCLE_COUNT: u32 = 0x0200;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaAudioDirectSoundOverflowEvent {
    channel_id: GbaAudioDirectSoundChannelId,
    cycle_offset: u32,
    post_trigger_cycle_count: Option<u32>,
}

impl GbaAudioController {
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
                let sample_post_trigger_cycle_count = timer_step_outcome.overflow_post_event_cycle_count(timer_id, overflow_index);
                self.consume_direct_sound_overflow(channel_id, &mut audio_step_outcome, sample_post_trigger_cycle_count);
            }
        }

        Ok(audio_step_outcome)
    }

    pub fn step_cycles(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        elapsed_cycles: u32,
        timer_step_outcome: &GbaTimerStepOutcome,
    ) -> Result<GbaAudioTimerStepOutcome, DolrusError> {
        let mut audio_step_outcome = GbaAudioTimerStepOutcome::default();
        if elapsed_cycles == 0 {
            return Ok(audio_step_outcome);
        }

        let enable_control = self.read_enable_control(register_bank)?;
        let direct_sound_control = self.read_direct_sound_control(register_bank)?;
        let bias_control = self.read_bias_control(register_bank)?;
        let sample_interval_cycle_count = bias_control.sample_interval_cycle_count();
        let direct_sound_overflow_events = if enable_control.master_enabled() {
            collect_direct_sound_overflow_events(direct_sound_control, timer_step_outcome, elapsed_cycles)
        } else {
            Vec::new()
        };
        let mut overflow_event_index = 0usize;
        let mut elapsed_step_cycles = 0u32;
        let mut remaining_cycles = elapsed_cycles;

        while remaining_cycles != 0 {
            let cycles_until_next_output_sample = cycles_until_next_output_sample(self.sample_frame_phase_cycles, sample_interval_cycle_count);
            let cycles_until_next_direct_sound_overflow = direct_sound_overflow_events
                .get(overflow_event_index)
                .map(|event| event.cycle_offset - elapsed_step_cycles)
                .unwrap_or(u32::MAX);
            let step_cycles = remaining_cycles
                .min(cycles_until_next_output_sample)
                .min(cycles_until_next_direct_sound_overflow);
            let reached_output_sample_boundary = step_cycles == cycles_until_next_output_sample;

            self.advance_psg_runtime_cycles(register_bank, step_cycles)?;
            self.advance_sample_frame_phase(step_cycles);
            elapsed_step_cycles += step_cycles;
            remaining_cycles -= step_cycles;

            while let Some(overflow_event) = direct_sound_overflow_events.get(overflow_event_index) {
                if overflow_event.cycle_offset != elapsed_step_cycles {
                    break;
                }

                self.consume_direct_sound_overflow(overflow_event.channel_id, &mut audio_step_outcome, overflow_event.post_trigger_cycle_count);
                overflow_event_index += 1;
            }

            if reached_output_sample_boundary {
                audio_step_outcome.record_produced_stereo_sample(self.current_mixed_stereo_sample(register_bank)?);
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
            self.sound1_square_channel_runtime
                .advance_cycles(psg_step_cycles, self.sound1_square_channel_playback_state);
            self.sound2_square_channel_runtime
                .advance_cycles(psg_step_cycles, self.sound2_square_channel_playback_state);
            self.sound4_noise_channel_runtime
                .advance_cycles(psg_step_cycles, self.sound4_noise_channel_playback_state);
            self.wave_channel_runtime
                .advance_cycles(psg_step_cycles, self.wave_channel_playback_state, self.wave_channel_control, &self.wave_ram)?;

            let frame_sequencer_step = self.frame_sequencer.advance_cycles(psg_step_cycles);
            if frame_sequencer_step.sweep_clock() {
                self.sound1_square_channel_sweep_state
                    .clock(&mut self.sound1_square_channel_playback_state);
                self.sound1_square_channel_runtime
                    .handle_playback_state_change(self.sound1_square_channel_playback_state);
            }
            if frame_sequencer_step.length_clock() {
                self.sound1_square_channel_playback_state.clock_length_counter();
                self.sound1_square_channel_runtime
                    .handle_playback_state_change(self.sound1_square_channel_playback_state);
                self.sound2_square_channel_playback_state.clock_length_counter();
                self.sound2_square_channel_runtime
                    .handle_playback_state_change(self.sound2_square_channel_playback_state);
                self.sound4_noise_channel_playback_state.clock_length_counter();
                self.sound4_noise_channel_runtime
                    .handle_playback_state_change(self.sound4_noise_channel_playback_state);
                self.wave_channel_playback_state.clock_length_counter();
                self.wave_channel_runtime
                    .handle_playback_state_change(self.wave_channel_playback_state);
                self.synchronize_visible_enable_status(register_bank);
            }
            if frame_sequencer_step.envelope_clock() {
                self.sound1_square_channel_playback_state.clock_envelope();
                self.sound1_square_channel_runtime
                    .handle_playback_state_change(self.sound1_square_channel_playback_state);
                self.sound2_square_channel_playback_state.clock_envelope();
                self.sound2_square_channel_runtime
                    .handle_playback_state_change(self.sound2_square_channel_playback_state);
                self.sound4_noise_channel_playback_state.clock_envelope();
                self.sound4_noise_channel_runtime
                    .handle_playback_state_change(self.sound4_noise_channel_playback_state);
            }

            remaining_cycles -= psg_step_cycles;
        }

        Ok(())
    }

    fn advance_sample_frame_phase(
        &mut self,
        additional_cycles: u32,
    ) {
        self.sample_frame_phase_cycles =
            ((u64::from(self.sample_frame_phase_cycles) + u64::from(additional_cycles)) % u64::from(GBA_AUDIO_SAMPLE_FRAME_CYCLE_COUNT)) as u32;
    }

    fn consume_direct_sound_overflow(
        &mut self,
        channel_id: GbaAudioDirectSoundChannelId,
        audio_step_outcome: &mut GbaAudioTimerStepOutcome,
        sample_post_trigger_cycle_count: Option<u32>,
    ) {
        let sample_outcome = self.direct_sound_channels[channel_id.index()].consume_sample_byte();
        audio_step_outcome.record_sample(channel_id, sample_outcome, sample_post_trigger_cycle_count);
    }

    pub(super) fn active_psg_status_mask(&self) -> u8 {
        self.sound1_square_channel_playback_state.active_status_mask()
            | self.sound2_square_channel_playback_state.active_status_mask()
            | self.sound4_noise_channel_playback_state.active_status_mask()
            | self.wave_channel_playback_state.active_status_mask()
    }

    fn current_psg_stereo_sample(
        &self,
        psg_mix_control: GbaAudioPsgMixControl,
        direct_sound_control: GbaAudioDirectSoundControl,
    ) -> (i32, i32) {
        let sound1_square_channel_sample = if self.sound1_square_channel_playback_state.playing() {
            i32::from(self.sound1_square_channel_runtime.current_sample())
        } else {
            0
        };
        let sound2_square_channel_sample = if self.sound2_square_channel_playback_state.playing() {
            i32::from(self.sound2_square_channel_runtime.current_sample())
        } else {
            0
        };
        let wave_channel_sample = if self.wave_channel_playback_state.playing() {
            i32::from(self.wave_channel_runtime.current_sample())
        } else {
            0
        };
        let sound4_noise_channel_sample = if self.sound4_noise_channel_playback_state.playing() {
            i32::from(self.sound4_noise_channel_runtime.current_sample())
        } else {
            0
        };
        let mut left_sample = 0;
        let mut right_sample = 0;

        if psg_mix_control.sound1_left_enabled() {
            left_sample += sound1_square_channel_sample;
        }
        if psg_mix_control.sound1_right_enabled() {
            right_sample += sound1_square_channel_sample;
        }
        if psg_mix_control.sound2_left_enabled() {
            left_sample += sound2_square_channel_sample;
        }
        if psg_mix_control.sound2_right_enabled() {
            right_sample += sound2_square_channel_sample;
        }
        if psg_mix_control.sound3_left_enabled() {
            left_sample += wave_channel_sample;
        }
        if psg_mix_control.sound3_right_enabled() {
            right_sample += wave_channel_sample;
        }
        if psg_mix_control.sound4_left_enabled() {
            left_sample += sound4_noise_channel_sample;
        }
        if psg_mix_control.sound4_right_enabled() {
            right_sample += sound4_noise_channel_sample;
        }

        left_sample <<= 3;
        right_sample <<= 3;
        left_sample *= i32::from(psg_mix_control.left_master_volume()) + 1;
        right_sample *= i32::from(psg_mix_control.right_master_volume()) + 1;

        let psg_master_shift = u32::from(4 - direct_sound_control.psg_master_volume());
        (left_sample >> psg_master_shift, right_sample >> psg_master_shift)
    }
}

fn collect_direct_sound_overflow_events(
    direct_sound_control: GbaAudioDirectSoundControl,
    timer_step_outcome: &GbaTimerStepOutcome,
    elapsed_cycles: u32,
) -> Vec<GbaAudioDirectSoundOverflowEvent> {
    let mut overflow_events = Vec::new();

    for channel_id in GbaAudioDirectSoundChannelId::ALL {
        let timer_id = direct_sound_control.timer_id(channel_id);
        let overflow_count = timer_step_outcome.overflow_count(timer_id);
        for overflow_index in 0..overflow_count {
            let post_trigger_cycle_count = timer_step_outcome.overflow_post_event_cycle_count(timer_id, overflow_index);
            let cycle_offset = post_trigger_cycle_count
                .map(|remaining_cycles_after_overflow| elapsed_cycles.saturating_sub(remaining_cycles_after_overflow))
                .unwrap_or(elapsed_cycles);
            overflow_events.push(GbaAudioDirectSoundOverflowEvent {
                channel_id,
                cycle_offset,
                post_trigger_cycle_count,
            });
        }
    }

    overflow_events.sort_unstable_by_key(|event| event.cycle_offset);
    overflow_events
}

fn cycles_until_next_output_sample(
    sample_frame_phase_cycles: u32,
    sample_interval_cycle_count: u32,
) -> u32 {
    let phase_remainder = sample_frame_phase_cycles % sample_interval_cycle_count;
    if phase_remainder == 0 {
        sample_interval_cycle_count
    } else {
        sample_interval_cycle_count - phase_remainder
    }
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
