mod channel_registers;
mod register_control;
mod register_write_dispatch;
mod runtime_mixing;

use common_types::ScratchVec;

use crate::{
    GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT, GbaAudioBiasControl, GbaAudioDirectSoundChannel, GbaAudioDirectSoundControl, GbaAudioEnableControl,
    GbaAudioFrameSequencer, GbaAudioNoiseChannelPlaybackState, GbaAudioNoiseChannelRuntime, GbaAudioSquareChannelPlaybackState,
    GbaAudioSquareChannelRuntime, GbaAudioSquareChannelSweepState, GbaAudioStereoSample, GbaAudioWaveChannelControl,
    GbaAudioWaveChannelPlaybackState, GbaAudioWaveChannelRuntime, GbaAudioWaveRam,
};

const GBA_AUDIO_SOUND1_ACTIVE_STATUS_BIT: u8 = 0x01;
const GBA_AUDIO_SOUND2_ACTIVE_STATUS_BIT: u8 = 0x02;
const GBA_AUDIO_BIAS_CONTROL_POWER_ON_VALUE: u16 = 0x0200;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaAudioController {
    bias_control: GbaAudioBiasControl,
    direct_sound_control: GbaAudioDirectSoundControl,
    direct_sound_channels: [GbaAudioDirectSoundChannel; GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT],
    enable_control: GbaAudioEnableControl,
    frame_sequencer: GbaAudioFrameSequencer,
    sample_frame_phase_cycles: u32,
    sound1_square_channel_playback_state: GbaAudioSquareChannelPlaybackState,
    sound1_square_channel_runtime: GbaAudioSquareChannelRuntime,
    sound1_square_channel_sweep_state: GbaAudioSquareChannelSweepState,
    sound2_square_channel_playback_state: GbaAudioSquareChannelPlaybackState,
    sound2_square_channel_runtime: GbaAudioSquareChannelRuntime,
    sound4_noise_channel_playback_state: GbaAudioNoiseChannelPlaybackState,
    sound4_noise_channel_runtime: GbaAudioNoiseChannelRuntime,
    wave_channel_control: GbaAudioWaveChannelControl,
    wave_channel_playback_state: GbaAudioWaveChannelPlaybackState,
    wave_channel_runtime: GbaAudioWaveChannelRuntime,
    wave_ram: GbaAudioWaveRam,
    step_produced_stereo_sample_scratch: ScratchVec<GbaAudioStereoSample>,
    step_timer_overflow_cycle_count_scratch: ScratchVec<u32>,
}

impl Default for GbaAudioController {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaAudioController {
    pub fn new() -> Self {
        Self {
            bias_control: GbaAudioBiasControl::new(GBA_AUDIO_BIAS_CONTROL_POWER_ON_VALUE),
            direct_sound_control: GbaAudioDirectSoundControl::new(0),
            direct_sound_channels: [
                GbaAudioDirectSoundChannel::new(),
                GbaAudioDirectSoundChannel::new(),
            ],
            enable_control: GbaAudioEnableControl::new(0),
            frame_sequencer: GbaAudioFrameSequencer::new(),
            sample_frame_phase_cycles: 0,
            sound1_square_channel_playback_state: GbaAudioSquareChannelPlaybackState::new(GBA_AUDIO_SOUND1_ACTIVE_STATUS_BIT),
            sound1_square_channel_runtime: GbaAudioSquareChannelRuntime::default(),
            sound1_square_channel_sweep_state: GbaAudioSquareChannelSweepState::default(),
            sound2_square_channel_playback_state: GbaAudioSquareChannelPlaybackState::new(GBA_AUDIO_SOUND2_ACTIVE_STATUS_BIT),
            sound2_square_channel_runtime: GbaAudioSquareChannelRuntime::default(),
            sound4_noise_channel_playback_state: GbaAudioNoiseChannelPlaybackState::default(),
            sound4_noise_channel_runtime: GbaAudioNoiseChannelRuntime::default(),
            wave_channel_control: GbaAudioWaveChannelControl::default(),
            wave_channel_playback_state: GbaAudioWaveChannelPlaybackState::default(),
            wave_channel_runtime: GbaAudioWaveChannelRuntime::default(),
            wave_ram: GbaAudioWaveRam::new(),
            step_produced_stereo_sample_scratch: ScratchVec::new(),
            step_timer_overflow_cycle_count_scratch: ScratchVec::new(),
        }
    }
}
