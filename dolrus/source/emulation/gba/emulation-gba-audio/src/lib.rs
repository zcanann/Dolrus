mod gba_audio_bias_control;
mod gba_audio_controller;
mod gba_audio_direct_sound_channel;
mod gba_audio_direct_sound_channel_id;
mod gba_audio_direct_sound_control;
mod gba_audio_enable_control;
mod gba_audio_frame_sequencer;
mod gba_audio_psg_mix_control;
mod gba_audio_square_channel_playback_state;
mod gba_audio_square_channel_runtime;
mod gba_audio_square_channel_sweep_state;
mod gba_audio_stereo_sample;
mod gba_audio_timer_step_outcome;
mod gba_audio_wave_channel_control;
mod gba_audio_wave_channel_playback_state;
mod gba_audio_wave_channel_runtime;
mod gba_audio_wave_ram;

#[cfg(test)]
mod gba_audio_controller_tests;

pub use gba_audio_bias_control::GbaAudioBiasControl;
pub use gba_audio_controller::GbaAudioController;
pub(crate) use gba_audio_direct_sound_channel::{GbaAudioDirectSoundChannel, GbaAudioDirectSoundSampleOutcome};
pub(crate) use gba_audio_direct_sound_channel_id::GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT;
pub use gba_audio_direct_sound_channel_id::GbaAudioDirectSoundChannelId;
pub use gba_audio_direct_sound_control::GbaAudioDirectSoundControl;
pub use gba_audio_enable_control::GbaAudioEnableControl;
pub(crate) use gba_audio_frame_sequencer::GbaAudioFrameSequencer;
pub(crate) use gba_audio_psg_mix_control::GbaAudioPsgMixControl;
pub(crate) use gba_audio_square_channel_playback_state::GbaAudioSquareChannelPlaybackState;
pub(crate) use gba_audio_square_channel_runtime::GbaAudioSquareChannelRuntime;
pub(crate) use gba_audio_square_channel_sweep_state::GbaAudioSquareChannelSweepState;
pub use gba_audio_stereo_sample::GbaAudioStereoSample;
pub use gba_audio_timer_step_outcome::{GbaAudioDirectSoundStepSummary, GbaAudioTimerStepOutcome};
pub(crate) use gba_audio_wave_channel_control::GbaAudioWaveChannelControl;
pub(crate) use gba_audio_wave_channel_playback_state::GbaAudioWaveChannelPlaybackState;
pub(crate) use gba_audio_wave_channel_runtime::GbaAudioWaveChannelRuntime;
pub(crate) use gba_audio_wave_ram::GbaAudioWaveRam;
