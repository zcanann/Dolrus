mod gba_audio_bias_control;
mod gba_audio_controller;
mod gba_audio_direct_sound_channel;
mod gba_audio_direct_sound_channel_id;
mod gba_audio_direct_sound_control;
mod gba_audio_enable_control;
mod gba_audio_timer_step_outcome;

#[cfg(test)]
mod gba_audio_controller_tests;

pub use gba_audio_bias_control::GbaAudioBiasControl;
pub use gba_audio_controller::GbaAudioController;
pub use gba_audio_direct_sound_channel::{GBA_AUDIO_DIRECT_SOUND_FIFO_WORD_CAPACITY, GbaAudioDirectSoundChannel, GbaAudioDirectSoundSampleOutcome};
pub use gba_audio_direct_sound_channel_id::{GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT, GbaAudioDirectSoundChannelId};
pub use gba_audio_direct_sound_control::GbaAudioDirectSoundControl;
pub use gba_audio_enable_control::GbaAudioEnableControl;
pub use gba_audio_timer_step_outcome::{GbaAudioDirectSoundStepSummary, GbaAudioTimerStepOutcome};
