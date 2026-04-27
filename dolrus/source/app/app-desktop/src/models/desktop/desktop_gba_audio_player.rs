use rodio::{ChannelCount, DeviceSinkBuilder, MixerDeviceSink, Sample, SampleRate, Source};
use runtime_gba_session::RuntimeGbaLinkedSessionAudioCallback;
use std::num::{NonZeroU16, NonZeroU32};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::time::Duration;

const GBA_AUDIO_CHANNEL_COUNT: u16 = 2;
const GBA_AUDIO_SAMPLE_RATE: u32 = 32_768;
const GBA_AUDIO_OUTPUT_QUEUE_CHUNK_CAPACITY: usize = 128;
const GBA_AUDIO_SAMPLE_SCALE: f32 = 1.0 / 32_768.0;

pub struct DesktopGbaAudioPlayer {
    _device_sink: MixerDeviceSink,
    sample_sender: SyncSender<Vec<Sample>>,
}

impl DesktopGbaAudioPlayer {
    pub fn new() -> Result<Self, String> {
        let mut device_sink = DeviceSinkBuilder::open_default_sink().map_err(|error| format!("Failed to open default desktop audio output: {error}"))?;
        device_sink.log_on_drop(false);
        let (sample_sender, sample_receiver) = mpsc::sync_channel(GBA_AUDIO_OUTPUT_QUEUE_CHUNK_CAPACITY);
        device_sink
            .mixer()
            .add(DesktopGbaAudioSource::new(sample_receiver));

        Ok(Self {
            _device_sink: device_sink,
            sample_sender,
        })
    }

    pub fn audio_callback(&self) -> RuntimeGbaLinkedSessionAudioCallback {
        let sample_sender = self.sample_sender.clone();
        Arc::new(move |samples| {
            if samples.is_empty() {
                return;
            }

            let mut interleaved_samples = Vec::with_capacity(samples.len() * usize::from(GBA_AUDIO_CHANNEL_COUNT));
            for sample in samples {
                interleaved_samples.push(sample_to_rodio_sample(sample.left()));
                interleaved_samples.push(sample_to_rodio_sample(sample.right()));
            }

            match sample_sender.try_send(interleaved_samples) {
                Ok(()) | Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {}
            }
        })
    }
}

struct DesktopGbaAudioSource {
    sample_receiver: Receiver<Vec<Sample>>,
    current_samples: Vec<Sample>,
    current_sample_index: usize,
    channels: ChannelCount,
    sample_rate: SampleRate,
}

impl DesktopGbaAudioSource {
    fn new(sample_receiver: Receiver<Vec<Sample>>) -> Self {
        Self {
            sample_receiver,
            current_samples: Vec::new(),
            current_sample_index: 0,
            channels: nonzero_channel_count(),
            sample_rate: nonzero_sample_rate(),
        }
    }

    fn refill_current_samples(&mut self) {
        if self.current_sample_index < self.current_samples.len() {
            return;
        }

        loop {
            match self.sample_receiver.try_recv() {
                Ok(next_samples) if next_samples.is_empty() => {}
                Ok(next_samples) => {
                    self.current_samples = next_samples;
                    self.current_sample_index = 0;
                    return;
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => return,
            }
        }
    }
}

impl Iterator for DesktopGbaAudioSource {
    type Item = Sample;

    fn next(&mut self) -> Option<Self::Item> {
        self.refill_current_samples();
        if self.current_sample_index >= self.current_samples.len() {
            return Some(0.0);
        }

        let sample = self.current_samples[self.current_sample_index];
        self.current_sample_index += 1;
        Some(sample)
    }
}

impl Source for DesktopGbaAudioSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        self.channels
    }

    fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

fn sample_to_rodio_sample(sample: i16) -> Sample {
    f32::from(sample) * GBA_AUDIO_SAMPLE_SCALE
}

fn nonzero_channel_count() -> ChannelCount {
    NonZeroU16::new(GBA_AUDIO_CHANNEL_COUNT).unwrap_or(NonZeroU16::MIN)
}

fn nonzero_sample_rate() -> SampleRate {
    NonZeroU32::new(GBA_AUDIO_SAMPLE_RATE).unwrap_or(NonZeroU32::MIN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use emulation_gba_audio::GbaAudioStereoSample;

    #[test]
    fn converts_gba_samples_to_interleaved_rodio_samples() {
        assert_eq!(sample_to_rodio_sample(0), 0.0);
        assert_eq!(sample_to_rodio_sample(16_384), 0.5);
        assert_eq!(sample_to_rodio_sample(-16_384), -0.5);
    }

    #[test]
    fn source_outputs_silence_when_the_queue_is_empty() {
        let (_sample_sender, sample_receiver) = mpsc::sync_channel(1);
        let mut audio_source = DesktopGbaAudioSource::new(sample_receiver);

        assert_eq!(audio_source.next(), Some(0.0));
        assert_eq!(audio_source.channels().get(), GBA_AUDIO_CHANNEL_COUNT);
        assert_eq!(audio_source.sample_rate().get(), GBA_AUDIO_SAMPLE_RATE);
    }

    #[test]
    fn source_outputs_queued_samples_before_falling_back_to_silence() {
        let (sample_sender, sample_receiver) = mpsc::sync_channel(1);
        sample_sender
            .try_send(vec![0.25, -0.25])
            .expect("test audio queue should accept the first chunk");
        let mut audio_source = DesktopGbaAudioSource::new(sample_receiver);

        assert_eq!(audio_source.next(), Some(0.25));
        assert_eq!(audio_source.next(), Some(-0.25));
        assert_eq!(audio_source.next(), Some(0.0));
    }

    #[test]
    fn callback_converts_stereo_samples_to_interleaved_output_chunks() {
        let (sample_sender, sample_receiver) = mpsc::sync_channel(1);
        let callback: RuntimeGbaLinkedSessionAudioCallback = Arc::new(move |samples| {
            let mut interleaved_samples = Vec::with_capacity(samples.len() * usize::from(GBA_AUDIO_CHANNEL_COUNT));
            for sample in samples {
                interleaved_samples.push(sample_to_rodio_sample(sample.left()));
                interleaved_samples.push(sample_to_rodio_sample(sample.right()));
            }
            sample_sender
                .try_send(interleaved_samples)
                .expect("test audio queue should accept the callback chunk");
        });

        callback(&[GbaAudioStereoSample::new(16_384, -16_384)]);

        assert_eq!(sample_receiver.try_recv(), Ok(vec![0.5, -0.5]));
    }
}
