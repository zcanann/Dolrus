use common_errors::DolrusError;

use crate::{GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT, GbaAudioDirectSoundChannelId, GbaAudioDirectSoundSampleOutcome, GbaAudioStereoSample};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaAudioDirectSoundStepSummary {
    first_dma_refill_post_trigger_cycle_count: Option<u32>,
    dma_refill_requested: bool,
    last_output_sample: i8,
    sample_count: u32,
}

impl GbaAudioDirectSoundStepSummary {
    pub const fn first_dma_refill_post_trigger_cycle_count(self) -> Option<u32> {
        self.first_dma_refill_post_trigger_cycle_count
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
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaAudioTimerStepOutcome {
    direct_sound_summaries: [GbaAudioDirectSoundStepSummary; GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT],
    produced_stereo_samples: Vec<GbaAudioStereoSample>,
}

impl GbaAudioTimerStepOutcome {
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
        &self.produced_stereo_samples
    }

    pub(crate) fn record_sample(
        &mut self,
        channel_id: GbaAudioDirectSoundChannelId,
        sample_outcome: GbaAudioDirectSoundSampleOutcome,
        sample_post_trigger_cycle_count: Option<u32>,
    ) {
        let summary = &mut self.direct_sound_summaries[channel_id.index()];
        if !summary.dma_refill_requested && sample_outcome.dma_refill_requested() {
            summary.first_dma_refill_post_trigger_cycle_count = sample_post_trigger_cycle_count;
        }
        summary.dma_refill_requested |= sample_outcome.dma_refill_requested();
        summary.last_output_sample = sample_outcome.output_sample();
        summary.sample_count += 1;
    }

    pub(crate) fn record_produced_stereo_sample(
        &mut self,
        stereo_sample: GbaAudioStereoSample,
    ) {
        self.produced_stereo_samples.push(stereo_sample);
    }

    pub fn accumulate_with_trailing_cycles(
        &mut self,
        other: Self,
        trailing_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        for channel_id in GbaAudioDirectSoundChannelId::ALL {
            let summary = &mut self.direct_sound_summaries[channel_id.index()];
            let other_summary = other.direct_sound_summaries[channel_id.index()];
            if summary.first_dma_refill_post_trigger_cycle_count.is_none() {
                if let Some(other_first_cycle_count) = other_summary.first_dma_refill_post_trigger_cycle_count {
                    summary.first_dma_refill_post_trigger_cycle_count = Some(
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
            .extend(other.produced_stereo_samples);

        Ok(())
    }
}
