use common_errors::DolrusError;
use common_types::{ScratchSpan, ScratchVec, ZeroIsNoneU32};

use crate::{GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT, GbaAudioDirectSoundChannelId, GbaAudioDirectSoundSampleOutcome, GbaAudioStereoSample};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaAudioDirectSoundStepSummary {
    first_dma_refill_post_trigger_cycle_count: ZeroIsNoneU32,
    dma_refill_requested: bool,
    last_output_sample: i8,
    sample_count: u32,
}

impl GbaAudioDirectSoundStepSummary {
    pub const fn new_for_accumulation_without_first_trigger_cycle_count(other: Self) -> Self {
        Self {
            first_dma_refill_post_trigger_cycle_count: ZeroIsNoneU32::none(),
            dma_refill_requested: other.dma_refill_requested,
            last_output_sample: other.last_output_sample,
            sample_count: other.sample_count,
        }
    }

    pub const fn first_dma_refill_post_trigger_cycle_count(self) -> Option<u32> {
        self.first_dma_refill_post_trigger_cycle_count.get()
    }

    pub const fn dma_refill_requested(self) -> bool {
        self.dma_refill_requested
    }

    pub const fn last_output_sample(self) -> i8 {
        self.last_output_sample
    }

    pub const fn sample_count(self) -> u32 {
        self.sample_count
    }

    pub fn accumulate_with_trailing_cycles(
        &mut self,
        other: Self,
        trailing_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        if self.first_dma_refill_post_trigger_cycle_count.is_none() {
            if let Some(other_first_cycle_count) = other.first_dma_refill_post_trigger_cycle_count() {
                self.first_dma_refill_post_trigger_cycle_count.set(
                    other_first_cycle_count
                        .checked_add(trailing_active_cycle_count)
                        .ok_or_else(|| DolrusError::new("GBA audio DMA refill cycle count accumulation overflowed"))?,
                );
            }
        }
        self.dma_refill_requested |= other.dma_refill_requested;
        if other.sample_count != 0 {
            self.last_output_sample = other.last_output_sample;
        }
        self.sample_count = self
            .sample_count
            .checked_add(other.sample_count)
            .ok_or_else(|| DolrusError::new("GBA audio sample count accumulation overflowed"))?;

        Ok(())
    }

    pub fn record_elapsed_trigger_cycle_count(
        &mut self,
        elapsed_active_cycle_count: u32,
    ) {
        if self.first_dma_refill_post_trigger_cycle_count.is_none() {
            self.first_dma_refill_post_trigger_cycle_count
                .set(elapsed_active_cycle_count);
        }
    }

    pub fn finalize_elapsed_trigger_cycle_count(
        &mut self,
        total_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        let Some(elapsed_active_cycle_count) = self.first_dma_refill_post_trigger_cycle_count() else {
            return Ok(());
        };
        self.first_dma_refill_post_trigger_cycle_count.set(
            total_active_cycle_count
                .checked_sub(elapsed_active_cycle_count)
                .ok_or_else(|| DolrusError::new("GBA audio elapsed trigger cycle count exceeded total active cycle count"))?,
        );
        Ok(())
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaAudioTimerStepOutcome {
    direct_sound_summaries: [GbaAudioDirectSoundStepSummary; GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT],
    produced_stereo_samples: ScratchVec<GbaAudioStereoSample>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaAudioTimerStepChunk {
    direct_sound_summaries: [GbaAudioDirectSoundStepSummary; GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT],
    produced_stereo_sample_span: ScratchSpan,
}

impl GbaAudioTimerStepChunk {
    pub const fn new(
        direct_sound_summaries: [GbaAudioDirectSoundStepSummary; GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT],
        produced_stereo_sample_span: ScratchSpan,
    ) -> Self {
        Self {
            direct_sound_summaries,
            produced_stereo_sample_span,
        }
    }

    pub const fn direct_sound_summary(
        self,
        channel_id: GbaAudioDirectSoundChannelId,
    ) -> GbaAudioDirectSoundStepSummary {
        self.direct_sound_summaries[channel_id.index()]
    }

    pub fn produced_stereo_samples<'a>(
        self,
        stereo_samples: &'a [GbaAudioStereoSample],
    ) -> &'a [GbaAudioStereoSample] {
        scratch_span_values(stereo_samples, self.produced_stereo_sample_span)
    }

    pub fn is_eventless(self) -> bool {
        self.direct_sound_summaries
            .iter()
            .all(|summary| summary.sample_count == 0 && !summary.dma_refill_requested)
            && self.produced_stereo_sample_span.len == 0
    }
}

impl GbaAudioTimerStepOutcome {
    pub fn reset(&mut self) {
        self.direct_sound_summaries = [GbaAudioDirectSoundStepSummary::default(); GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT];
        self.produced_stereo_samples.reset();
    }

    #[cfg(test)]
    pub(crate) fn from_chunk(
        audio_step_chunk: GbaAudioTimerStepChunk,
        produced_stereo_samples: &[GbaAudioStereoSample],
    ) -> Self {
        let mut outcome = Self::default();
        outcome.direct_sound_summaries = audio_step_chunk.direct_sound_summaries;
        outcome
            .produced_stereo_samples
            .extend_from_slice(audio_step_chunk.produced_stereo_samples(produced_stereo_samples));
        outcome
    }

    pub fn any_dma_refill_requested(&self) -> bool {
        self.direct_sound_summaries
            .iter()
            .any(|summary| summary.dma_refill_requested)
    }

    pub fn direct_sound_summary(
        &self,
        channel_id: GbaAudioDirectSoundChannelId,
    ) -> GbaAudioDirectSoundStepSummary {
        self.direct_sound_summaries[channel_id.index()]
    }

    pub fn produced_stereo_samples(&self) -> &[GbaAudioStereoSample] {
        self.produced_stereo_samples.as_slice()
    }

    pub fn accumulate_with_trailing_cycles(
        &mut self,
        other: Self,
        trailing_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        self.accumulate_chunk_with_trailing_cycles(
            GbaAudioTimerStepChunk::new(
                other.direct_sound_summaries,
                ScratchSpan {
                    start: 0,
                    len: other.produced_stereo_samples.as_slice().len(),
                },
            ),
            other.produced_stereo_samples.as_slice(),
            trailing_active_cycle_count,
        )
    }

    pub fn accumulate_chunk_with_trailing_cycles(
        &mut self,
        audio_step_chunk: GbaAudioTimerStepChunk,
        produced_stereo_samples: &[GbaAudioStereoSample],
        trailing_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        for channel_id in GbaAudioDirectSoundChannelId::ALL {
            let summary = &mut self.direct_sound_summaries[channel_id.index()];
            let other_summary = audio_step_chunk.direct_sound_summary(channel_id);
            if summary.first_dma_refill_post_trigger_cycle_count.is_none() {
                if let Some(other_first_cycle_count) = other_summary.first_dma_refill_post_trigger_cycle_count() {
                    summary.first_dma_refill_post_trigger_cycle_count.set(
                        other_first_cycle_count
                            .checked_add(trailing_active_cycle_count)
                            .ok_or_else(|| DolrusError::new("GBA audio DMA refill cycle count accumulation overflowed"))?,
                    );
                }
            }
            summary.dma_refill_requested |= other_summary.dma_refill_requested;
            if other_summary.sample_count != 0 {
                summary.last_output_sample = other_summary.last_output_sample;
            }
            summary.sample_count = summary
                .sample_count
                .checked_add(other_summary.sample_count)
                .ok_or_else(|| DolrusError::new("GBA audio sample count accumulation overflowed"))?;
        }

        self.produced_stereo_samples
            .extend_from_slice(audio_step_chunk.produced_stereo_samples(produced_stereo_samples));

        Ok(())
    }
}

pub fn record_audio_sample_summary(
    direct_sound_summaries: &mut [GbaAudioDirectSoundStepSummary; GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT],
    channel_id: GbaAudioDirectSoundChannelId,
    sample_outcome: GbaAudioDirectSoundSampleOutcome,
    sample_post_trigger_cycle_count: Option<u32>,
) {
    let summary = &mut direct_sound_summaries[channel_id.index()];
    if !summary.dma_refill_requested && sample_outcome.dma_refill_requested() {
        summary.first_dma_refill_post_trigger_cycle_count = ZeroIsNoneU32::from_option(sample_post_trigger_cycle_count);
    }
    summary.dma_refill_requested |= sample_outcome.dma_refill_requested();
    summary.last_output_sample = sample_outcome.output_sample();
    summary.sample_count += 1;
}

pub fn record_produced_stereo_sample_in_scratch(
    produced_stereo_sample_scratch: &mut ScratchVec<GbaAudioStereoSample>,
    produced_stereo_sample_span: &mut ScratchSpan,
    stereo_sample: GbaAudioStereoSample,
) {
    if produced_stereo_sample_span.len == 0 {
        produced_stereo_sample_span.start = produced_stereo_sample_scratch.len();
    }
    produced_stereo_sample_span.len += 1;
    produced_stereo_sample_scratch.push(stereo_sample);
}

fn scratch_span_values<T>(
    values: &[T],
    span: ScratchSpan,
) -> &[T] {
    &values[span.start..span.start + span.len]
}
