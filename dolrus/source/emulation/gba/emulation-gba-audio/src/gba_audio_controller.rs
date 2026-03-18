mod channel_registers;
mod register_control;
mod register_write_dispatch;
mod runtime_mixing;

use crate::{
    GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT, GbaAudioDirectSoundChannel, GbaAudioFrameSequencer, GbaAudioNoiseChannelPlaybackState, GbaAudioNoiseChannelRuntime,
    GbaAudioSquareChannelPlaybackState, GbaAudioSquareChannelRuntime, GbaAudioSquareChannelSweepState, GbaAudioWaveChannelControl,
    GbaAudioWaveChannelPlaybackState, GbaAudioWaveChannelRuntime, GbaAudioWaveRam,
};

const GBA_AUDIO_SOUND1_ACTIVE_STATUS_BIT: u8 = 0x01;
const GBA_AUDIO_SOUND2_ACTIVE_STATUS_BIT: u8 = 0x02;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaAudioController {
    direct_sound_channels: [GbaAudioDirectSoundChannel; GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT],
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
        }
    }
}
