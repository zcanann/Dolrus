use common_errors::DolrusError;
use common_types::{FrameIndex, ScratchSpan, ScratchVec};
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_audio::{GbaAudioDirectSoundChannelId, GbaAudioDirectSoundStepSummary, GbaAudioStereoSample, GbaAudioTimerStepChunk};
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaTransferStepOutcome};
use emulation_gba_ppu::GbaPpuStepOutcome;
use emulation_gba_serial::GbaSerialStepOutcome;
use emulation_gba_timers::{GBA_TIMER_COUNT, GbaTimerId};

const GBA_MACHINE_AUDIO_DIRECT_SOUND_CHANNEL_COUNT: usize = GbaAudioDirectSoundChannelId::ALL.len();
pub const GBA_MACHINE_DMA_SERVICE_TRIGGER_COUNT: usize = 5;
pub const GBA_MACHINE_DMA_TRANSFER_TIMING_COUNT: usize = 4;
pub const GBA_MACHINE_DMA_CHANNEL_COUNT: usize = GbaDmaChannelId::ALL.len();
pub const GBA_MACHINE_DMA_TRANSFER_WIDTH_COUNT: usize = 2;
pub const GBA_MACHINE_DMA_ADDRESS_REGION_COUNT: usize = 16;
pub const GBA_MACHINE_DMA_REMAINING_UNIT_BUCKET_COUNT: usize = 8;
pub const GBA_MACHINE_RUNTIME_BOUNDARY_DIAGNOSTIC_REASON_COUNT: usize = 7;
pub const GBA_MACHINE_RUNTIME_BOUNDARY_SPAN_BUCKET_COUNT: usize = 8;
pub const GBA_MACHINE_EFFECT_GRAPH_REFINEMENT_SAMPLE_COUNT: usize = 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineEffectGraphRefinementSample {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    count: u32,
}

impl Default for GbaMachineEffectGraphRefinementSample {
    fn default() -> Self {
        Self {
            instruction_address: 0,
            execution_mode: ArmExecutionMode::Arm,
            count: 0,
        }
    }
}

impl GbaMachineEffectGraphRefinementSample {
    pub const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        count: u32,
    ) -> Self {
        Self {
            instruction_address,
            execution_mode,
            count,
        }
    }

    pub const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub const fn count(self) -> u32 {
        self.count
    }

    pub const fn is_empty(self) -> bool {
        self.count == 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineDmaServiceTrigger {
    ImmediatePending,
    PostInstruction,
    AudioFifo,
    HBlank,
    VBlank,
}

impl GbaMachineDmaServiceTrigger {
    pub const ALL: [Self; GBA_MACHINE_DMA_SERVICE_TRIGGER_COUNT] = [
        Self::ImmediatePending,
        Self::PostInstruction,
        Self::AudioFifo,
        Self::HBlank,
        Self::VBlank,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::ImmediatePending => 0,
            Self::PostInstruction => 1,
            Self::AudioFifo => 2,
            Self::HBlank => 3,
            Self::VBlank => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::ImmediatePending => "immediate_pending",
            Self::PostInstruction => "post_instruction",
            Self::AudioFifo => "audio_fifo",
            Self::HBlank => "hblank",
            Self::VBlank => "vblank",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineDmaServiceDiagnostics {
    transfer_count: u32,
    completed_channel_transfer_count: u32,
    audio_mmio_replay_unsafe_transfer_count: u32,
    trigger_counts: [u32; GBA_MACHINE_DMA_SERVICE_TRIGGER_COUNT],
    transfer_timing_counts: [u32; GBA_MACHINE_DMA_TRANSFER_TIMING_COUNT],
    channel_counts: [u32; GBA_MACHINE_DMA_CHANNEL_COUNT],
    transfer_width_counts: [u32; GBA_MACHINE_DMA_TRANSFER_WIDTH_COUNT],
    source_region_counts: [u32; GBA_MACHINE_DMA_ADDRESS_REGION_COUNT],
    destination_region_counts: [u32; GBA_MACHINE_DMA_ADDRESS_REGION_COUNT],
    remaining_transfer_unit_bucket_counts: [u32; GBA_MACHINE_DMA_REMAINING_UNIT_BUCKET_COUNT],
}

impl GbaMachineDmaServiceDiagnostics {
    pub const fn transfer_count(self) -> u32 {
        self.transfer_count
    }

    pub const fn completed_channel_transfer_count(self) -> u32 {
        self.completed_channel_transfer_count
    }

    pub const fn audio_mmio_replay_unsafe_transfer_count(self) -> u32 {
        self.audio_mmio_replay_unsafe_transfer_count
    }

    pub const fn trigger_counts(self) -> [u32; GBA_MACHINE_DMA_SERVICE_TRIGGER_COUNT] {
        self.trigger_counts
    }

    pub const fn transfer_timing_counts(self) -> [u32; GBA_MACHINE_DMA_TRANSFER_TIMING_COUNT] {
        self.transfer_timing_counts
    }

    pub const fn channel_counts(self) -> [u32; GBA_MACHINE_DMA_CHANNEL_COUNT] {
        self.channel_counts
    }

    pub const fn transfer_width_counts(self) -> [u32; GBA_MACHINE_DMA_TRANSFER_WIDTH_COUNT] {
        self.transfer_width_counts
    }

    pub const fn source_region_counts(self) -> [u32; GBA_MACHINE_DMA_ADDRESS_REGION_COUNT] {
        self.source_region_counts
    }

    pub const fn destination_region_counts(self) -> [u32; GBA_MACHINE_DMA_ADDRESS_REGION_COUNT] {
        self.destination_region_counts
    }

    pub const fn remaining_transfer_unit_bucket_counts(self) -> [u32; GBA_MACHINE_DMA_REMAINING_UNIT_BUCKET_COUNT] {
        self.remaining_transfer_unit_bucket_counts
    }

    pub(crate) fn accumulate(
        &mut self,
        other: Self,
    ) {
        if other.transfer_count == 0 {
            return;
        }

        self.transfer_count = self.transfer_count.saturating_add(other.transfer_count);
        self.completed_channel_transfer_count = self
            .completed_channel_transfer_count
            .saturating_add(other.completed_channel_transfer_count);
        self.audio_mmio_replay_unsafe_transfer_count = self
            .audio_mmio_replay_unsafe_transfer_count
            .saturating_add(other.audio_mmio_replay_unsafe_transfer_count);
        saturating_add_counter_array(&mut self.trigger_counts, other.trigger_counts);
        saturating_add_counter_array(&mut self.transfer_timing_counts, other.transfer_timing_counts);
        saturating_add_counter_array(&mut self.channel_counts, other.channel_counts);
        saturating_add_counter_array(&mut self.transfer_width_counts, other.transfer_width_counts);
        saturating_add_counter_array(&mut self.source_region_counts, other.source_region_counts);
        saturating_add_counter_array(&mut self.destination_region_counts, other.destination_region_counts);
        saturating_add_counter_array(&mut self.remaining_transfer_unit_bucket_counts, other.remaining_transfer_unit_bucket_counts);
    }

    pub(crate) fn record_transfer(
        &mut self,
        trigger: GbaMachineDmaServiceTrigger,
        transfer_outcome: &GbaDmaTransferStepOutcome,
        audio_mmio_timed_replay_safe: bool,
    ) {
        self.transfer_count = self.transfer_count.saturating_add(1);
        if transfer_outcome.completed_channel_transfer() {
            self.completed_channel_transfer_count = self.completed_channel_transfer_count.saturating_add(1);
        }
        if !audio_mmio_timed_replay_safe {
            self.audio_mmio_replay_unsafe_transfer_count = self.audio_mmio_replay_unsafe_transfer_count.saturating_add(1);
        }
        self.trigger_counts[trigger.index()] = self.trigger_counts[trigger.index()].saturating_add(1);
        self.transfer_timing_counts[transfer_outcome.transfer_timing().index()] =
            self.transfer_timing_counts[transfer_outcome.transfer_timing().index()].saturating_add(1);
        self.channel_counts[transfer_outcome.channel_id().index()] = self.channel_counts[transfer_outcome.channel_id().index()].saturating_add(1);
        self.transfer_width_counts[transfer_outcome.transfer_width().index()] =
            self.transfer_width_counts[transfer_outcome.transfer_width().index()].saturating_add(1);
        self.source_region_counts[dma_address_region_index(transfer_outcome.source_address())] =
            self.source_region_counts[dma_address_region_index(transfer_outcome.source_address())].saturating_add(1);
        self.destination_region_counts[dma_address_region_index(transfer_outcome.destination_address())] =
            self.destination_region_counts[dma_address_region_index(transfer_outcome.destination_address())].saturating_add(1);
        let remaining_bucket = dma_remaining_transfer_unit_bucket_index(transfer_outcome.remaining_transfer_unit_count());
        self.remaining_transfer_unit_bucket_counts[remaining_bucket] = self.remaining_transfer_unit_bucket_counts[remaining_bucket].saturating_add(1);
    }
}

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
    dma_service_diagnostics: GbaMachineDmaServiceDiagnostics,
    effect_graph_refinement_recent_sample_index: u8,
    effect_graph_refinement_sample_count: u8,
    effect_graph_refinement_samples: [GbaMachineEffectGraphRefinementSample; GBA_MACHINE_EFFECT_GRAPH_REFINEMENT_SAMPLE_COUNT],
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
        self.dma_service_diagnostics = GbaMachineDmaServiceDiagnostics::default();
        self.effect_graph_refinement_recent_sample_index = 0;
        self.effect_graph_refinement_sample_count = 0;
        self.effect_graph_refinement_samples = [GbaMachineEffectGraphRefinementSample::default(); GBA_MACHINE_EFFECT_GRAPH_REFINEMENT_SAMPLE_COUNT];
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

    pub const fn dma_service_diagnostics(&self) -> GbaMachineDmaServiceDiagnostics {
        self.dma_service_diagnostics
    }

    pub const fn executed_arm7tdmi_instruction_count(&self) -> u32 {
        self.executed_arm7tdmi_instruction_count
    }

    pub const fn effect_graph_refinement_samples(&self) -> &[GbaMachineEffectGraphRefinementSample; GBA_MACHINE_EFFECT_GRAPH_REFINEMENT_SAMPLE_COUNT] {
        &self.effect_graph_refinement_samples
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

    pub(crate) fn record_effect_graph_refinement_sample(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) {
        self.record_effect_graph_refinement_sample_count(instruction_address, execution_mode, 1);
    }

    pub(crate) fn record_effect_graph_refinement_sample_count(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        count: u32,
    ) {
        if count == 0 {
            return;
        }

        let used_sample_count = usize::from(self.effect_graph_refinement_sample_count).min(GBA_MACHINE_EFFECT_GRAPH_REFINEMENT_SAMPLE_COUNT);
        let recent_sample_index = usize::from(self.effect_graph_refinement_recent_sample_index);
        if recent_sample_index < used_sample_count {
            let recent_sample = &mut self.effect_graph_refinement_samples[recent_sample_index];
            if recent_sample.instruction_address == instruction_address && recent_sample.execution_mode == execution_mode {
                recent_sample.count = recent_sample.count.saturating_add(count);
                return;
            }
        }

        let mut replacement_sample_index = 0;
        let mut replacement_sample_count = u32::MAX;
        for sample_index in 0..used_sample_count {
            let sample = &mut self.effect_graph_refinement_samples[sample_index];
            if sample.instruction_address == instruction_address && sample.execution_mode == execution_mode {
                sample.count = sample.count.saturating_add(count);
                self.effect_graph_refinement_recent_sample_index = sample_index as u8;
                return;
            }
            if sample.count < replacement_sample_count {
                replacement_sample_count = sample.count;
                replacement_sample_index = sample_index;
            }
        }

        let sample_index = if used_sample_count < GBA_MACHINE_EFFECT_GRAPH_REFINEMENT_SAMPLE_COUNT {
            self.effect_graph_refinement_sample_count = self.effect_graph_refinement_sample_count.saturating_add(1);
            used_sample_count
        } else {
            replacement_sample_index
        };
        self.effect_graph_refinement_recent_sample_index = sample_index as u8;
        self.effect_graph_refinement_samples[sample_index] = GbaMachineEffectGraphRefinementSample::new(instruction_address, execution_mode, count);
    }

    #[cfg(test)]
    fn effect_graph_refinement_sample_count_for_tests(&self) -> u8 {
        self.effect_graph_refinement_sample_count
    }

    #[cfg(test)]
    fn effect_graph_refinement_recent_sample_index_for_tests(&self) -> u8 {
        self.effect_graph_refinement_recent_sample_index
    }

    pub(crate) fn record_effect_graph_refinement_sequential_samples(
        &mut self,
        first_instruction_address: u32,
        execution_mode: ArmExecutionMode,
        count: u32,
    ) {
        if count == 0 {
            return;
        }
        if count as usize > GBA_MACHINE_EFFECT_GRAPH_REFINEMENT_SAMPLE_COUNT {
            self.record_effect_graph_refinement_sample_count(first_instruction_address, execution_mode, count);
            return;
        }

        let instruction_width_bytes = execution_mode.instruction_width_bytes();
        let mut instruction_address = first_instruction_address;
        for _ in 0..count {
            self.record_effect_graph_refinement_sample(instruction_address, execution_mode);
            instruction_address = instruction_address.wrapping_add(instruction_width_bytes);
        }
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

    pub(crate) fn record_dma_service_diagnostics(
        &mut self,
        dma_service_diagnostics: GbaMachineDmaServiceDiagnostics,
    ) {
        if dma_service_diagnostics.transfer_count() == 0 {
            return;
        }

        self.dma_service_diagnostics.accumulate(dma_service_diagnostics);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_graph_refinement_samples_accumulate_without_allocation() {
        let mut outcome = GbaMachineStepOutcome::default();

        outcome.record_effect_graph_refinement_sample(0x0800_0010, ArmExecutionMode::Thumb);
        outcome.record_effect_graph_refinement_sample_count(0x0800_0010, ArmExecutionMode::Thumb, 4);
        outcome.record_effect_graph_refinement_sample(0x0800_0020, ArmExecutionMode::Arm);

        let samples = outcome.effect_graph_refinement_samples();
        assert_eq!(samples[0], GbaMachineEffectGraphRefinementSample::new(0x0800_0010, ArmExecutionMode::Thumb, 5));
        assert_eq!(samples[1], GbaMachineEffectGraphRefinementSample::new(0x0800_0020, ArmExecutionMode::Arm, 1));
        assert!(samples[2].is_empty());
        assert_eq!(outcome.effect_graph_refinement_sample_count_for_tests(), 2);
        assert_eq!(outcome.effect_graph_refinement_recent_sample_index_for_tests(), 1);

        outcome.reset();

        assert_eq!(outcome.effect_graph_refinement_sample_count_for_tests(), 0);
        assert_eq!(outcome.effect_graph_refinement_recent_sample_index_for_tests(), 0);
        assert!(
            outcome
                .effect_graph_refinement_samples()
                .iter()
                .all(|sample| sample.is_empty())
        );
    }

    #[test]
    fn effect_graph_refinement_sequential_samples_record_exact_small_run_pcs() {
        let mut outcome = GbaMachineStepOutcome::default();

        outcome.record_effect_graph_refinement_sequential_samples(0x0800_0010, ArmExecutionMode::Thumb, 3);
        outcome.record_effect_graph_refinement_sequential_samples(0x0800_0100, ArmExecutionMode::Arm, 2);
        outcome.record_effect_graph_refinement_sequential_samples(0x0800_0012, ArmExecutionMode::Thumb, 2);

        let samples = outcome.effect_graph_refinement_samples();
        assert_eq!(samples[0], GbaMachineEffectGraphRefinementSample::new(0x0800_0010, ArmExecutionMode::Thumb, 1));
        assert_eq!(samples[1], GbaMachineEffectGraphRefinementSample::new(0x0800_0012, ArmExecutionMode::Thumb, 2));
        assert_eq!(samples[2], GbaMachineEffectGraphRefinementSample::new(0x0800_0014, ArmExecutionMode::Thumb, 2));
        assert_eq!(samples[3], GbaMachineEffectGraphRefinementSample::new(0x0800_0100, ArmExecutionMode::Arm, 1));
        assert_eq!(samples[4], GbaMachineEffectGraphRefinementSample::new(0x0800_0104, ArmExecutionMode::Arm, 1));
        assert!(samples[5].is_empty());
    }

    #[test]
    fn effect_graph_refinement_sequential_samples_keep_long_runs_aggregate() {
        let mut outcome = GbaMachineStepOutcome::default();

        outcome.record_effect_graph_refinement_sequential_samples(
            0x0800_0010,
            ArmExecutionMode::Thumb,
            (GBA_MACHINE_EFFECT_GRAPH_REFINEMENT_SAMPLE_COUNT + 1) as u32,
        );

        let samples = outcome.effect_graph_refinement_samples();
        assert_eq!(
            samples[0],
            GbaMachineEffectGraphRefinementSample::new(
                0x0800_0010,
                ArmExecutionMode::Thumb,
                (GBA_MACHINE_EFFECT_GRAPH_REFINEMENT_SAMPLE_COUNT + 1) as u32,
            )
        );
        assert!(samples[1].is_empty());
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

const fn dma_address_region_index(address: u32) -> usize {
    ((address >> 24) & 0x0F) as usize
}

const fn dma_remaining_transfer_unit_bucket_index(remaining_transfer_unit_count: u32) -> usize {
    match remaining_transfer_unit_count {
        0 => 0,
        1 => 1,
        2..=4 => 2,
        5..=16 => 3,
        17..=64 => 4,
        65..=256 => 5,
        257..=1024 => 6,
        _ => 7,
    }
}

fn saturating_add_counter_array<const N: usize>(
    target: &mut [u32; N],
    other: [u32; N],
) {
    for (target_count, other_count) in target.iter_mut().zip(other) {
        *target_count = target_count.saturating_add(other_count);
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
