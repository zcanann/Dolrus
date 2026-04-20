use common_types::ScratchVec;
use emulation_gba_audio::GbaAudioStereoSample;

use super::audio_mmio_replay::{GbaMachineAudioMmioHalfwordSnapshot, GbaMachineInstructionAudioMmioWriteEvent};
use super::step::GbaMachineRuntimeStepChunk;

#[derive(Debug, Default)]
pub(super) struct GbaMachineRuntimeScratch {
    pub(super) instruction_audio_mmio_snapshot_halfwords: ScratchVec<GbaMachineAudioMmioHalfwordSnapshot>,
    pub(super) instruction_audio_mmio_write_events: ScratchVec<GbaMachineInstructionAudioMmioWriteEvent>,
    pub(super) runtime_audio_stereo_samples: ScratchVec<GbaAudioStereoSample>,
    pub(super) runtime_step_chunks: ScratchVec<GbaMachineRuntimeStepChunk>,
    pub(super) runtime_timer_overflow_cycle_counts: ScratchVec<u32>,
}

impl GbaMachineRuntimeScratch {
    pub(super) fn instruction_audio_mmio_replay_scratch(
        &mut self,
    ) -> (
        &mut ScratchVec<GbaMachineAudioMmioHalfwordSnapshot>,
        &mut ScratchVec<GbaMachineInstructionAudioMmioWriteEvent>,
    ) {
        (
            &mut self.instruction_audio_mmio_snapshot_halfwords,
            &mut self.instruction_audio_mmio_write_events,
        )
    }

    pub(super) fn instruction_audio_mmio_snapshot_halfwords(&self) -> &[GbaMachineAudioMmioHalfwordSnapshot] {
        self.instruction_audio_mmio_snapshot_halfwords.as_slice()
    }

    pub(super) fn instruction_audio_mmio_write_events(&self) -> &[GbaMachineInstructionAudioMmioWriteEvent] {
        self.instruction_audio_mmio_write_events.as_slice()
    }

    pub(super) fn begin_runtime_step(&mut self) {
        self.runtime_audio_stereo_samples.reset();
        self.runtime_timer_overflow_cycle_counts.reset();
    }

    pub(super) fn runtime_audio_stereo_samples(&self) -> &[GbaAudioStereoSample] {
        self.runtime_audio_stereo_samples.as_slice()
    }

    pub(super) fn runtime_timer_overflow_cycle_counts(&self) -> &[u32] {
        self.runtime_timer_overflow_cycle_counts.as_slice()
    }

    pub(super) fn runtime_step_timer_and_audio_scratch(
        &mut self,
    ) -> (&[u32], &mut ScratchVec<GbaAudioStereoSample>) {
        (
            self.runtime_timer_overflow_cycle_counts.as_slice(),
            &mut self.runtime_audio_stereo_samples,
        )
    }

    pub(super) fn take_runtime_step_chunks(&mut self) -> ScratchVec<GbaMachineRuntimeStepChunk> {
        std::mem::take(&mut self.runtime_step_chunks)
    }

    pub(super) fn store_runtime_step_chunks(
        &mut self,
        chunks: ScratchVec<GbaMachineRuntimeStepChunk>,
    ) {
        self.runtime_step_chunks = chunks;
    }
}
