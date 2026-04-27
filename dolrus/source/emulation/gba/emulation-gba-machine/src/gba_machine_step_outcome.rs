use common_errors::DolrusError;
use common_types::{FrameIndex, ScratchSpan, ScratchVec};
use emulation_gba_audio::{GbaAudioDirectSoundChannelId, GbaAudioDirectSoundStepSummary, GbaAudioStereoSample, GbaAudioTimerStepChunk};
use emulation_gba_ppu::GbaPpuStepOutcome;
use emulation_gba_serial::GbaSerialStepOutcome;
use emulation_gba_timers::{GBA_TIMER_COUNT, GbaTimerId};

const GBA_MACHINE_AUDIO_DIRECT_SOUND_CHANNEL_COUNT: usize = GbaAudioDirectSoundChannelId::ALL.len();
pub const GBA_MACHINE_RUNTIME_BOUNDARY_DIAGNOSTIC_REASON_COUNT: usize = 7;
pub const GBA_MACHINE_RUNTIME_BOUNDARY_SPAN_BUCKET_COUNT: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineRuntimeBoundaryDiagnosticReason {
    PpuPhaseEdge,
    AudioSample,
    TimerOverflow,
    SerialTransfer,
    IrqEntryDeadline,
    LowPowerWake,
    AudioMmioReplayWrite,
}

impl GbaMachineRuntimeBoundaryDiagnosticReason {
    pub const ALL: [Self; GBA_MACHINE_RUNTIME_BOUNDARY_DIAGNOSTIC_REASON_COUNT] = [
        Self::PpuPhaseEdge,
        Self::AudioSample,
        Self::TimerOverflow,
        Self::SerialTransfer,
        Self::IrqEntryDeadline,
        Self::LowPowerWake,
        Self::AudioMmioReplayWrite,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::PpuPhaseEdge => 0,
            Self::AudioSample => 1,
            Self::TimerOverflow => 2,
            Self::SerialTransfer => 3,
            Self::IrqEntryDeadline => 4,
            Self::LowPowerWake => 5,
            Self::AudioMmioReplayWrite => 6,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::PpuPhaseEdge => "ppu_phase_edge",
            Self::AudioSample => "audio_sample",
            Self::TimerOverflow => "timer_overflow",
            Self::SerialTransfer => "serial_transfer",
            Self::IrqEntryDeadline => "irq_entry_deadline",
            Self::LowPowerWake => "low_power_wake",
            Self::AudioMmioReplayWrite => "audio_mmio_replay_write",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineRuntimeBoundaryDiagnostics {
    exact_boundary_cycle_count: u32,
    failed_eventless_advance_count: u32,
    hardware_chunk_count: u32,
    eventless_advance_count: u32,
    reason_counts: [u32; GBA_MACHINE_RUNTIME_BOUNDARY_DIAGNOSTIC_REASON_COUNT],
    span_bucket_counts: [u32; GBA_MACHINE_RUNTIME_BOUNDARY_SPAN_BUCKET_COUNT],
}

impl GbaMachineRuntimeBoundaryDiagnostics {
    pub const fn exact_boundary_cycle_count(self) -> u32 {
        self.exact_boundary_cycle_count
    }

    pub const fn failed_eventless_advance_count(self) -> u32 {
        self.failed_eventless_advance_count
    }

    pub const fn hardware_chunk_count(self) -> u32 {
        self.hardware_chunk_count
    }

    pub const fn eventless_advance_count(self) -> u32 {
        self.eventless_advance_count
    }

    pub const fn reason_counts(self) -> [u32; GBA_MACHINE_RUNTIME_BOUNDARY_DIAGNOSTIC_REASON_COUNT] {
        self.reason_counts
    }

    pub const fn span_bucket_counts(self) -> [u32; GBA_MACHINE_RUNTIME_BOUNDARY_SPAN_BUCKET_COUNT] {
        self.span_bucket_counts
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineAudioStepOutcomeView<'a> {
    direct_sound_summaries: &'a [GbaAudioDirectSoundStepSummary; GBA_MACHINE_AUDIO_DIRECT_SOUND_CHANNEL_COUNT],
    produced_stereo_sample_span: ScratchSpan,
    produced_stereo_samples: &'a [GbaAudioStereoSample],
}

impl GbaMachineAudioStepOutcomeView<'_> {
    pub fn any_dma_refill_requested(&self) -> bool {
        self.direct_sound_summaries
            .iter()
            .any(|summary| summary.dma_refill_requested())
    }

    pub fn direct_sound_summary(
        &self,
        channel_id: GbaAudioDirectSoundChannelId,
    ) -> GbaAudioDirectSoundStepSummary {
        self.direct_sound_summaries[channel_id.index()]
    }

    pub fn produced_stereo_samples(&self) -> &[GbaAudioStereoSample] {
        scratch_span_values(self.produced_stereo_samples, self.produced_stereo_sample_span)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineTimerStepOutcomeView<'a> {
    overflow_counts: &'a [u32; GBA_TIMER_COUNT],
    overflow_post_event_cycle_count_spans: &'a [ScratchSpan; GBA_TIMER_COUNT],
    overflow_post_event_cycle_counts: &'a [u32],
}

impl GbaMachineTimerStepOutcomeView<'_> {
    pub fn any_overflowed(&self) -> bool {
        self.overflow_counts
            .iter()
            .any(|overflow_count| *overflow_count != 0)
    }

    pub fn total_overflow_count(&self) -> u32 {
        self.overflow_counts.iter().sum()
    }

    pub fn overflow_count(
        &self,
        timer_id: GbaTimerId,
    ) -> u32 {
        self.overflow_counts[timer_id.index()]
    }

    pub fn first_overflow_post_event_cycle_count(
        &self,
        timer_id: GbaTimerId,
    ) -> Option<u32> {
        self.overflow_post_event_cycle_count(timer_id, 0)
    }

    pub fn overflow_post_event_cycle_count(
        &self,
        timer_id: GbaTimerId,
        overflow_index: u32,
    ) -> Option<u32> {
        self.overflow_post_event_cycle_counts(timer_id)
            .get(overflow_index as usize)
            .copied()
    }

    pub fn overflow_post_event_cycle_counts(
        &self,
        timer_id: GbaTimerId,
    ) -> &[u32] {
        scratch_span_values(
            self.overflow_post_event_cycle_counts,
            self.overflow_post_event_cycle_count_spans[timer_id.index()],
        )
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineStepOutcome {
    audio_direct_sound_summaries: [GbaAudioDirectSoundStepSummary; GBA_MACHINE_AUDIO_DIRECT_SOUND_CHANNEL_COUNT],
    audio_produced_stereo_sample_span: ScratchSpan,
    audio_produced_stereo_samples: ScratchVec<GbaAudioStereoSample>,
    completed_frame_handoff_count: u32,
    executed_arm7tdmi_instruction_count: u32,
    hblank_dma_activation_count: u32,
    latest_completed_frame_index: Option<FrameIndex>,
    ppu_step_outcome: GbaPpuStepOutcome,
    runtime_boundary_diagnostics: GbaMachineRuntimeBoundaryDiagnostics,
    serial_step_outcome: GbaSerialStepOutcome,
    serviced_dma_transfer_count: u32,
    special_dma_activation_count: u32,
    timer_overflow_counts: [u32; GBA_TIMER_COUNT],
    timer_overflow_post_event_cycle_count_spans: [ScratchSpan; GBA_TIMER_COUNT],
    timer_overflow_post_event_cycle_counts: ScratchVec<u32>,
    vblank_dma_activation_count: u32,
}

impl GbaMachineStepOutcome {
    pub fn reset(&mut self) {
        self.audio_direct_sound_summaries = [GbaAudioDirectSoundStepSummary::default(); GBA_MACHINE_AUDIO_DIRECT_SOUND_CHANNEL_COUNT];
        self.audio_produced_stereo_sample_span = ScratchSpan::empty();
        self.audio_produced_stereo_samples.reset();
        self.completed_frame_handoff_count = 0;
        self.executed_arm7tdmi_instruction_count = 0;
        self.hblank_dma_activation_count = 0;
        self.latest_completed_frame_index = None;
        self.ppu_step_outcome = GbaPpuStepOutcome::default();
        self.runtime_boundary_diagnostics = GbaMachineRuntimeBoundaryDiagnostics::default();
        self.serial_step_outcome = GbaSerialStepOutcome::default();
        self.serviced_dma_transfer_count = 0;
        self.special_dma_activation_count = 0;
        self.timer_overflow_counts = [0; GBA_TIMER_COUNT];
        self.timer_overflow_post_event_cycle_count_spans = [ScratchSpan::empty(); GBA_TIMER_COUNT];
        self.timer_overflow_post_event_cycle_counts.reset();
        self.vblank_dma_activation_count = 0;
    }

    pub fn audio_step_outcome(&self) -> GbaMachineAudioStepOutcomeView<'_> {
        GbaMachineAudioStepOutcomeView {
            direct_sound_summaries: &self.audio_direct_sound_summaries,
            produced_stereo_sample_span: self.audio_produced_stereo_sample_span,
            produced_stereo_samples: self.audio_produced_stereo_samples.as_slice(),
        }
    }

    pub const fn completed_frame_handoff_count(&self) -> u32 {
        self.completed_frame_handoff_count
    }

    pub const fn executed_arm7tdmi_instruction_count(&self) -> u32 {
        self.executed_arm7tdmi_instruction_count
    }

    pub const fn hblank_dma_activation_count(&self) -> u32 {
        self.hblank_dma_activation_count
    }

    pub const fn latest_completed_frame_index(&self) -> Option<FrameIndex> {
        self.latest_completed_frame_index
    }

    pub const fn ppu_step_outcome(&self) -> &GbaPpuStepOutcome {
        &self.ppu_step_outcome
    }

    pub const fn runtime_boundary_diagnostics(&self) -> GbaMachineRuntimeBoundaryDiagnostics {
        self.runtime_boundary_diagnostics
    }

    pub const fn serial_step_outcome(&self) -> &GbaSerialStepOutcome {
        &self.serial_step_outcome
    }

    pub const fn serviced_dma_transfer_count(&self) -> u32 {
        self.serviced_dma_transfer_count
    }

    pub const fn special_dma_activation_count(&self) -> u32 {
        self.special_dma_activation_count
    }

    pub fn timer_step_outcome(&self) -> GbaMachineTimerStepOutcomeView<'_> {
        GbaMachineTimerStepOutcomeView {
            overflow_counts: &self.timer_overflow_counts,
            overflow_post_event_cycle_count_spans: &self.timer_overflow_post_event_cycle_count_spans,
            overflow_post_event_cycle_counts: self.timer_overflow_post_event_cycle_counts.as_slice(),
        }
    }

    pub const fn vblank_dma_activation_count(&self) -> u32 {
        self.vblank_dma_activation_count
    }

    pub(crate) fn accumulate_audio_step_chunk_with_trailing_cycles(
        &mut self,
        audio_step_chunk: GbaAudioTimerStepChunk,
        produced_stereo_samples: &[GbaAudioStereoSample],
        trailing_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        for channel_id in GbaAudioDirectSoundChannelId::ALL {
            self.audio_direct_sound_summaries[channel_id.index()]
                .accumulate_with_trailing_cycles(audio_step_chunk.direct_sound_summary(channel_id), trailing_active_cycle_count)?;
        }

        let produced_stereo_samples = audio_step_chunk.produced_stereo_samples(produced_stereo_samples);
        if !produced_stereo_samples.is_empty() {
            if self.audio_produced_stereo_sample_span.len == 0 {
                self.audio_produced_stereo_sample_span.start = self.audio_produced_stereo_samples.len();
            }
            self.audio_produced_stereo_sample_span.len = self
                .audio_produced_stereo_sample_span
                .len
                .checked_add(produced_stereo_samples.len())
                .ok_or_else(|| DolrusError::new("GBA machine audio produced stereo sample span overflowed"))?;
            self.audio_produced_stereo_samples
                .extend_from_slice(produced_stereo_samples);
        }

        Ok(())
    }

    pub(crate) fn record_audio_step_chunk_summary_with_elapsed_cycles(
        &mut self,
        audio_step_chunk: GbaAudioTimerStepChunk,
        active_cycle_count_before_chunk: u32,
        chunk_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        for channel_id in GbaAudioDirectSoundChannelId::ALL {
            let other_summary = audio_step_chunk.direct_sound_summary(channel_id);
            let summary = &mut self.audio_direct_sound_summaries[channel_id.index()];
            if let Some(remaining_active_cycle_count_after_trigger) = other_summary.first_dma_refill_post_trigger_cycle_count() {
                summary.record_elapsed_trigger_cycle_count(elapsed_active_cycle_count_through_event(
                    active_cycle_count_before_chunk,
                    chunk_active_cycle_count,
                    remaining_active_cycle_count_after_trigger,
                    "GBA machine audio elapsed trigger cycle count overflowed",
                )?);
            }
            summary.accumulate_with_trailing_cycles(
                GbaAudioDirectSoundStepSummary::new_for_accumulation_without_first_trigger_cycle_count(other_summary),
                0,
            )?;
        }

        Ok(())
    }

    pub(crate) fn record_audio_produced_stereo_samples(
        &mut self,
        produced_stereo_samples: &[GbaAudioStereoSample],
    ) -> Result<(), DolrusError> {
        if !produced_stereo_samples.is_empty() {
            if self.audio_produced_stereo_sample_span.len == 0 {
                self.audio_produced_stereo_sample_span.start = self.audio_produced_stereo_samples.len();
            }
            self.audio_produced_stereo_sample_span.len = self
                .audio_produced_stereo_sample_span
                .len
                .checked_add(produced_stereo_samples.len())
                .ok_or_else(|| DolrusError::new("GBA machine audio produced stereo sample span overflowed"))?;
            self.audio_produced_stereo_samples
                .extend_from_slice(produced_stereo_samples);
        }

        Ok(())
    }

    pub(crate) fn accumulate_timer_summary_with_trailing_cycles(
        &mut self,
        timer_id: GbaTimerId,
        overflow_count: u32,
        overflow_post_event_cycle_counts: &[u32],
        trailing_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        let timer_index = timer_id.index();
        self.timer_overflow_counts[timer_index] = self.timer_overflow_counts[timer_index]
            .checked_add(overflow_count)
            .ok_or_else(|| DolrusError::new("GBA timer step overflow count accumulation overflowed"))?;

        if !overflow_post_event_cycle_counts.is_empty() && self.timer_overflow_post_event_cycle_count_spans[timer_index].len == 0 {
            self.timer_overflow_post_event_cycle_count_spans[timer_index].start = self.timer_overflow_post_event_cycle_counts.len();
        }
        for overflow_post_event_cycle_count in overflow_post_event_cycle_counts {
            let shifted_cycle_count = overflow_post_event_cycle_count
                .checked_add(trailing_active_cycle_count)
                .ok_or_else(|| DolrusError::new("GBA timer step post-overflow cycle count accumulation overflowed"))?;
            self.timer_overflow_post_event_cycle_count_spans[timer_index].len = self.timer_overflow_post_event_cycle_count_spans[timer_index]
                .len
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("GBA machine timer overflow span length overflowed"))?;
            self.timer_overflow_post_event_cycle_counts
                .push(shifted_cycle_count);
        }

        Ok(())
    }

    pub(crate) fn record_timer_step_chunk_with_elapsed_cycles(
        &mut self,
        timer_step_chunk: emulation_gba_timers::GbaTimerStepChunk,
        timer_overflow_cycle_counts: &[u32],
        active_cycle_count_before_chunk: u32,
        chunk_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        for timer_id in GbaTimerId::ALL {
            let timer_index = timer_id.index();
            self.timer_overflow_counts[timer_index] = self.timer_overflow_counts[timer_index]
                .checked_add(timer_step_chunk.overflow_count(timer_id))
                .ok_or_else(|| DolrusError::new("GBA timer step overflow count accumulation overflowed"))?;

            let overflow_post_event_cycle_counts = timer_step_chunk.overflow_post_event_cycle_counts(timer_overflow_cycle_counts, timer_id);
            if !overflow_post_event_cycle_counts.is_empty() && self.timer_overflow_post_event_cycle_count_spans[timer_index].len == 0 {
                self.timer_overflow_post_event_cycle_count_spans[timer_index].start = self.timer_overflow_post_event_cycle_counts.len();
            }
            for overflow_post_event_cycle_count in overflow_post_event_cycle_counts {
                let elapsed_active_cycle_count = elapsed_active_cycle_count_through_event(
                    active_cycle_count_before_chunk,
                    chunk_active_cycle_count,
                    *overflow_post_event_cycle_count,
                    "GBA timer elapsed overflow cycle count overflowed",
                )?;
                self.timer_overflow_post_event_cycle_count_spans[timer_index].len = self.timer_overflow_post_event_cycle_count_spans[timer_index]
                    .len
                    .checked_add(1)
                    .ok_or_else(|| DolrusError::new("GBA machine timer overflow span length overflowed"))?;
                self.timer_overflow_post_event_cycle_counts
                    .push(elapsed_active_cycle_count);
            }
        }

        Ok(())
    }

    pub(crate) fn finalize_elapsed_event_cycle_counts(
        &mut self,
        total_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        for direct_sound_summary in &mut self.audio_direct_sound_summaries {
            direct_sound_summary.finalize_elapsed_trigger_cycle_count(total_active_cycle_count)?;
        }
        for overflow_post_event_cycle_count in self.timer_overflow_post_event_cycle_counts.as_mut_slice() {
            *overflow_post_event_cycle_count = total_active_cycle_count
                .checked_sub(*overflow_post_event_cycle_count)
                .ok_or_else(|| DolrusError::new("GBA timer elapsed overflow cycle count exceeded total active cycle count"))?;
        }

        Ok(())
    }

    pub(crate) fn set_ppu_step_outcome(
        &mut self,
        ppu_step_outcome: GbaPpuStepOutcome,
    ) {
        self.ppu_step_outcome = ppu_step_outcome;
    }

    pub(crate) fn set_serial_step_outcome(
        &mut self,
        serial_step_outcome: GbaSerialStepOutcome,
    ) {
        self.serial_step_outcome = serial_step_outcome;
    }

    pub(crate) fn record_completed_frame_handoffs(
        &mut self,
        completed_frame_handoff_count: u32,
        latest_completed_frame_index: FrameIndex,
    ) {
        self.completed_frame_handoff_count += completed_frame_handoff_count;
        self.latest_completed_frame_index = Some(latest_completed_frame_index);
    }

    pub(crate) fn record_executed_arm7tdmi_instructions(
        &mut self,
        executed_arm7tdmi_instruction_count: u32,
    ) {
        self.executed_arm7tdmi_instruction_count += executed_arm7tdmi_instruction_count;
    }

    pub(crate) fn record_hblank_dma_activation(&mut self) {
        self.hblank_dma_activation_count += 1;
    }

    pub(crate) fn record_runtime_boundary_eventless_advance(
        &mut self,
        active_cycle_count: u32,
    ) {
        self.runtime_boundary_diagnostics.eventless_advance_count = self
            .runtime_boundary_diagnostics
            .eventless_advance_count
            .saturating_add(1);
        self.record_runtime_boundary_span(active_cycle_count);
    }

    pub(crate) fn record_runtime_boundary_exact_cycle_reason(
        &mut self,
        reason: GbaMachineRuntimeBoundaryDiagnosticReason,
    ) {
        self.runtime_boundary_diagnostics.reason_counts[reason.index()] = self.runtime_boundary_diagnostics.reason_counts[reason.index()].saturating_add(1);
    }

    pub(crate) fn record_runtime_boundary_exact_cycle(&mut self) {
        self.runtime_boundary_diagnostics.exact_boundary_cycle_count = self
            .runtime_boundary_diagnostics
            .exact_boundary_cycle_count
            .saturating_add(1);
        self.record_runtime_boundary_span(1);
    }

    pub(crate) fn record_runtime_boundary_failed_eventless_advance(&mut self) {
        self.runtime_boundary_diagnostics.failed_eventless_advance_count = self
            .runtime_boundary_diagnostics
            .failed_eventless_advance_count
            .saturating_add(1);
    }

    pub(crate) fn record_runtime_boundary_hardware_chunk(
        &mut self,
        active_cycle_count: u32,
    ) {
        self.runtime_boundary_diagnostics.hardware_chunk_count = self
            .runtime_boundary_diagnostics
            .hardware_chunk_count
            .saturating_add(1);
        self.record_runtime_boundary_span(active_cycle_count);
    }

    fn record_runtime_boundary_span(
        &mut self,
        active_cycle_count: u32,
    ) {
        let span_bucket_index = runtime_boundary_span_bucket_index(active_cycle_count);
        self.runtime_boundary_diagnostics.span_bucket_counts[span_bucket_index] =
            self.runtime_boundary_diagnostics.span_bucket_counts[span_bucket_index].saturating_add(1);
    }

    pub(crate) fn record_serviced_dma_transfers(
        &mut self,
        serviced_dma_transfer_count: u32,
    ) {
        self.serviced_dma_transfer_count += serviced_dma_transfer_count;
    }

    pub(crate) fn record_special_dma_activation(&mut self) {
        self.special_dma_activation_count += 1;
    }

    pub(crate) fn record_vblank_dma_activation(&mut self) {
        self.vblank_dma_activation_count += 1;
    }

    pub fn record_serial_transfer_ready_post_event_cycle_count(
        &mut self,
        remaining_cycles_after_transfer_ready: u32,
    ) {
        self.serial_step_outcome
            .record_transfer_ready_to_finish(remaining_cycles_after_transfer_ready);
    }
}

const fn runtime_boundary_span_bucket_index(active_cycle_count: u32) -> usize {
    match active_cycle_count {
        0 => 0,
        1 => 1,
        2..=8 => 2,
        9..=32 => 3,
        33..=128 => 4,
        129..=512 => 5,
        513..=2048 => 6,
        _ => 7,
    }
}

fn scratch_span_values<T>(
    values: &[T],
    span: ScratchSpan,
) -> &[T] {
    &values[span.start..span.start + span.len]
}

fn elapsed_active_cycle_count_through_event(
    active_cycle_count_before_chunk: u32,
    chunk_active_cycle_count: u32,
    remaining_active_cycle_count_after_event: u32,
    overflow_message: &str,
) -> Result<u32, DolrusError> {
    let elapsed_active_cycle_count_within_chunk = chunk_active_cycle_count
        .checked_sub(remaining_active_cycle_count_after_event)
        .ok_or_else(|| DolrusError::new("GBA machine event cycle count underflowed within a runtime chunk"))?;
    active_cycle_count_before_chunk
        .checked_add(elapsed_active_cycle_count_within_chunk)
        .ok_or_else(|| DolrusError::new(overflow_message))
}
