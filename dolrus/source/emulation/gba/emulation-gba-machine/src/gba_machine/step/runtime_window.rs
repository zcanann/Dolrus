use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineRuntimeBoundaryReason {
    PpuPhaseEdge,
    AudioSample,
    TimerOverflow,
    SerialTransfer,
    IrqEntryDeadline,
    LowPowerWake,
    AudioMmioReplayWrite,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineRuntimeBoundaryReasonSet {
    pub(super) bitmask: u8,
}

impl GbaMachineRuntimeBoundaryReasonSet {
    const PPU_PHASE_EDGE_BIT: u8 = 1 << 0;
    const AUDIO_SAMPLE_BIT: u8 = 1 << 1;
    const TIMER_OVERFLOW_BIT: u8 = 1 << 2;
    const SERIAL_TRANSFER_BIT: u8 = 1 << 3;
    const IRQ_ENTRY_DEADLINE_BIT: u8 = 1 << 4;
    const LOW_POWER_WAKE_BIT: u8 = 1 << 5;
    const AUDIO_MMIO_REPLAY_WRITE_BIT: u8 = 1 << 6;

    pub(super) fn insert(
        &mut self,
        reason: GbaMachineRuntimeBoundaryReason,
    ) {
        self.bitmask |= match reason {
            GbaMachineRuntimeBoundaryReason::PpuPhaseEdge => Self::PPU_PHASE_EDGE_BIT,
            GbaMachineRuntimeBoundaryReason::AudioSample => Self::AUDIO_SAMPLE_BIT,
            GbaMachineRuntimeBoundaryReason::TimerOverflow => Self::TIMER_OVERFLOW_BIT,
            GbaMachineRuntimeBoundaryReason::SerialTransfer => Self::SERIAL_TRANSFER_BIT,
            GbaMachineRuntimeBoundaryReason::IrqEntryDeadline => Self::IRQ_ENTRY_DEADLINE_BIT,
            GbaMachineRuntimeBoundaryReason::LowPowerWake => Self::LOW_POWER_WAKE_BIT,
            GbaMachineRuntimeBoundaryReason::AudioMmioReplayWrite => Self::AUDIO_MMIO_REPLAY_WRITE_BIT,
        };
    }

    pub(super) fn contains(
        self,
        reason: GbaMachineRuntimeBoundaryReason,
    ) -> bool {
        self.bitmask
            & match reason {
                GbaMachineRuntimeBoundaryReason::PpuPhaseEdge => Self::PPU_PHASE_EDGE_BIT,
                GbaMachineRuntimeBoundaryReason::AudioSample => Self::AUDIO_SAMPLE_BIT,
                GbaMachineRuntimeBoundaryReason::TimerOverflow => Self::TIMER_OVERFLOW_BIT,
                GbaMachineRuntimeBoundaryReason::SerialTransfer => Self::SERIAL_TRANSFER_BIT,
                GbaMachineRuntimeBoundaryReason::IrqEntryDeadline => Self::IRQ_ENTRY_DEADLINE_BIT,
                GbaMachineRuntimeBoundaryReason::LowPowerWake => Self::LOW_POWER_WAKE_BIT,
                GbaMachineRuntimeBoundaryReason::AudioMmioReplayWrite => Self::AUDIO_MMIO_REPLAY_WRITE_BIT,
            }
            != 0
    }

    pub(super) const fn contains_eventful_runtime_boundary(self) -> bool {
        self.bitmask & (Self::PPU_PHASE_EDGE_BIT | Self::AUDIO_SAMPLE_BIT | Self::TIMER_OVERFLOW_BIT | Self::SERIAL_TRANSFER_BIT) != 0
    }

    pub(super) const fn eventful_runtime_boundary_reasons(self) -> Self {
        Self {
            bitmask: self.bitmask & (Self::PPU_PHASE_EDGE_BIT | Self::AUDIO_SAMPLE_BIT | Self::TIMER_OVERFLOW_BIT | Self::SERIAL_TRANSFER_BIT),
        }
    }

    pub(super) const fn contains_scheduler_only_runtime_boundary(self) -> bool {
        self.bitmask & (Self::IRQ_ENTRY_DEADLINE_BIT | Self::LOW_POWER_WAKE_BIT | Self::AUDIO_MMIO_REPLAY_WRITE_BIT) != 0
            && !self.contains_eventful_runtime_boundary()
    }

    pub(super) const fn contains_carriable_scheduler_only_runtime_boundary(self) -> bool {
        self.bitmask & (Self::IRQ_ENTRY_DEADLINE_BIT | Self::AUDIO_MMIO_REPLAY_WRITE_BIT) != 0
            && self.bitmask & !(Self::IRQ_ENTRY_DEADLINE_BIT | Self::AUDIO_MMIO_REPLAY_WRITE_BIT) == 0
    }

    pub(super) const fn contains_only_irq_entry_deadline(self) -> bool {
        self.bitmask == Self::IRQ_ENTRY_DEADLINE_BIT
    }
}

impl GbaMachineRuntimeBoundaryReason {
    pub(super) const fn diagnostic_reason(self) -> GbaMachineRuntimeBoundaryDiagnosticReason {
        match self {
            Self::PpuPhaseEdge => GbaMachineRuntimeBoundaryDiagnosticReason::PpuPhaseEdge,
            Self::AudioSample => GbaMachineRuntimeBoundaryDiagnosticReason::AudioSample,
            Self::TimerOverflow => GbaMachineRuntimeBoundaryDiagnosticReason::TimerOverflow,
            Self::SerialTransfer => GbaMachineRuntimeBoundaryDiagnosticReason::SerialTransfer,
            Self::IrqEntryDeadline => GbaMachineRuntimeBoundaryDiagnosticReason::IrqEntryDeadline,
            Self::LowPowerWake => GbaMachineRuntimeBoundaryDiagnosticReason::LowPowerWake,
            Self::AudioMmioReplayWrite => GbaMachineRuntimeBoundaryDiagnosticReason::AudioMmioReplayWrite,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineRuntimeBoundary {
    pub(super) cycle_count: u32,
    pub(super) reasons: GbaMachineRuntimeBoundaryReasonSet,
}

impl GbaMachineRuntimeBoundary {
    pub(super) fn new(
        cycle_count: u32,
        reason: GbaMachineRuntimeBoundaryReason,
    ) -> Self {
        let mut reasons = GbaMachineRuntimeBoundaryReasonSet::default();
        reasons.insert(reason);
        Self { cycle_count, reasons }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineLocalQuietWindowProof {
    pub(super) cycle_count: u32,
    pub(super) stopping_reasons: Option<GbaMachineRuntimeBoundaryReasonSet>,
}

impl GbaMachineLocalQuietWindowProof {
    pub(super) const fn capped_by_request(cycle_count: u32) -> Self {
        Self {
            cycle_count,
            stopping_reasons: None,
        }
    }

    pub(super) const fn stopped_by_boundary(boundary: GbaMachineRuntimeBoundary) -> Self {
        Self {
            cycle_count: boundary.cycle_count,
            stopping_reasons: Some(boundary.reasons),
        }
    }

    pub(super) const fn cycle_count(self) -> u32 {
        self.cycle_count
    }

    pub(super) const fn reaches_request_cap(
        self,
        requested_cycle_count: u32,
    ) -> bool {
        self.cycle_count == requested_cycle_count && self.stopping_reasons.is_none()
    }

    pub(super) const fn eventless_prefix_before_eventful_boundary(self) -> Option<u32> {
        let Some(stopping_reasons) = self.stopping_reasons else {
            return None;
        };
        if stopping_reasons.contains_eventful_runtime_boundary() {
            return Some(self.cycle_count.saturating_sub(1));
        }

        None
    }

    pub(super) const fn proves_eventless_runtime_advance(
        self,
        active_cycle_count: u32,
    ) -> bool {
        if active_cycle_count == 0 {
            return true;
        }

        match self.stopping_reasons {
            Some(stopping_reasons) => {
                self.cycle_count > active_cycle_count
                    || (self.cycle_count == active_cycle_count && stopping_reasons.contains_carriable_scheduler_only_runtime_boundary())
            }
            None => self.cycle_count >= active_cycle_count,
        }
    }

    pub(super) const fn eventful_stopping_reasons_at_exact_boundary(
        self,
        active_cycle_count: u32,
    ) -> Option<GbaMachineRuntimeBoundaryReasonSet> {
        let Some(stopping_reasons) = self.stopping_reasons else {
            return None;
        };
        if active_cycle_count != 0 && self.cycle_count == active_cycle_count && stopping_reasons.contains_eventful_runtime_boundary() {
            return Some(stopping_reasons.eventful_runtime_boundary_reasons());
        }

        None
    }

    pub(super) const fn eventful_stopping_reasons_within_runtime_advance(
        self,
        active_cycle_count: u32,
    ) -> Option<GbaMachineRuntimeBoundaryReasonSet> {
        let Some(stopping_reasons) = self.stopping_reasons else {
            return None;
        };
        if self.cycle_count != 0 && self.cycle_count < active_cycle_count && stopping_reasons.contains_eventful_runtime_boundary() {
            return Some(stopping_reasons.eventful_runtime_boundary_reasons());
        }

        None
    }

    pub(super) const fn stops_at_only_irq_entry_deadline(self) -> bool {
        match self.stopping_reasons {
            Some(stopping_reasons) => stopping_reasons.contains_only_irq_entry_deadline(),
            None => false,
        }
    }

    pub(super) const fn consume_runtime_advance(
        &mut self,
        active_cycle_count: u32,
    ) {
        self.cycle_count = self.cycle_count.saturating_sub(active_cycle_count);
    }

    #[cfg(test)]
    pub(super) const fn stopping_reasons(self) -> Option<GbaMachineRuntimeBoundaryReasonSet> {
        self.stopping_reasons
    }
}

pub(super) struct GbaMachineInstructionRuntimeWindow<'window> {
    batched_cycle_count: &'window mut u32,
    deadline_cycle_count: u32,
    quiet_window: &'window mut GbaMachineLocalQuietWindowProof,
}

impl<'window> GbaMachineInstructionRuntimeWindow<'window> {
    pub(super) fn new(
        batched_cycle_count: &'window mut u32,
        deadline_cycle_count: u32,
        quiet_window: &'window mut GbaMachineLocalQuietWindowProof,
    ) -> Self {
        Self {
            batched_cycle_count,
            deadline_cycle_count,
            quiet_window,
        }
    }

    pub(super) fn cycle_budget(
        &self,
        available_cycles: u32,
    ) -> u32 {
        self.deadline_cycle_count
            .saturating_sub(*self.batched_cycle_count)
            .min(available_cycles)
    }

    pub(super) fn can_batch_cycles(
        &self,
        cycle_count: u32,
    ) -> Result<bool, DolrusError> {
        Ok(self
            .batched_cycle_count
            .checked_add(cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine batched runtime instruction cycle count overflowed while checking the active window"))?
            <= self.deadline_cycle_count)
    }

    pub(super) fn has_batched_cycles(&self) -> bool {
        *self.batched_cycle_count != 0
    }

    pub(super) fn batched_cycle_count(&self) -> u32 {
        *self.batched_cycle_count
    }

    pub(super) fn has_remaining_cycle_budget(
        &self,
        available_cycles: u32,
    ) -> bool {
        self.cycle_budget(available_cycles) != 0
    }

    pub(super) fn quiet_window(&self) -> GbaMachineLocalQuietWindowProof {
        *self.quiet_window
    }

    pub(super) fn open_quiet_window(
        &mut self,
        machine: &mut GbaMachine,
        available_cycles: u32,
        runtime_quiet_window_candidate: bool,
    ) -> Result<Option<GbaMachineLocalQuietWindowProof>, DolrusError> {
        let quiet_window = if self.has_batched_cycles() {
            Some(*self.quiet_window)
        } else if !runtime_quiet_window_candidate {
            *self.quiet_window = GbaMachineLocalQuietWindowProof::default();
            None
        } else if self.quiet_window.cycle_count() != 0 {
            Some(*self.quiet_window)
        } else {
            *self.quiet_window = machine_local_runtime_quiet_window(machine, available_cycles)?;
            Some(*self.quiet_window)
        };

        self.deadline_cycle_count = quiet_window.map_or(0, GbaMachineLocalQuietWindowProof::cycle_count);
        Ok(quiet_window)
    }

    pub(super) fn record_batched_cycles(
        &mut self,
        cycle_count: u32,
        overflow_message: &str,
    ) -> Result<(), DolrusError> {
        *self.batched_cycle_count = self
            .batched_cycle_count
            .checked_add(cycle_count)
            .ok_or_else(|| DolrusError::new(overflow_message))?;
        Ok(())
    }

    pub(super) fn is_exactly_full(&self) -> bool {
        *self.batched_cycle_count != 0 && *self.batched_cycle_count == self.deadline_cycle_count
    }

    pub(super) fn exactly_full_boundary_allows_active_tail_continuation(&self) -> bool {
        self.is_exactly_full()
            && self
                .quiet_window
                .stopping_reasons
                .is_some_and(GbaMachineRuntimeBoundaryReasonSet::contains_only_irq_entry_deadline)
    }

    pub(super) fn quiet_window_mut_if(
        &mut self,
        should_include_quiet_window: bool,
    ) -> Option<&mut GbaMachineLocalQuietWindowProof> {
        should_include_quiet_window.then_some(self.quiet_window)
    }

    pub(super) fn flush_with_proven_quiet_window(
        &mut self,
        machine: &mut GbaMachine,
        machine_step_outcome: &mut GbaMachineStepOutcome,
        arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
        runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
        step_collection: GbaMachineStepCollection,
    ) -> Result<(), DolrusError> {
        if !self.has_batched_cycles() {
            return Ok(());
        }

        service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
            machine,
            machine_step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            *self.batched_cycle_count,
            step_collection,
            Some(self.quiet_window),
            None,
            Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::BatchedInstructionRuntime),
        )?;
        *self.batched_cycle_count = 0;
        Ok(())
    }

    pub(super) fn service_rejected_cycles_with_proven_quiet_window(
        &mut self,
        machine: &mut GbaMachine,
        machine_step_outcome: &mut GbaMachineStepOutcome,
        arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
        runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
        active_cycle_count: u32,
        step_collection: GbaMachineStepCollection,
        rejected_proof_source: GbaMachineArm7tdmiRejectedProofRuntimeFlushSource,
    ) -> Result<(), DolrusError> {
        service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
            machine,
            machine_step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            active_cycle_count,
            step_collection,
            Some(self.quiet_window),
            None,
            Some(rejected_proof_source),
        )
    }

    pub(super) fn service_instruction_boundaries(
        &mut self,
        machine: &mut GbaMachine,
        machine_step_outcome: &mut GbaMachineStepOutcome,
        arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
        runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
        instruction_step: &GbaMachineArm7tdmiInstructionStep,
        decoded_handler_kind: Option<DecodedHandlerKind>,
        thumb_load_store_runtime_flush_diagnostic: Option<GbaMachineArm7tdmiThumbLoadStoreRuntimeFlushDiagnostic>,
        active_cycle_count: u32,
        post_instruction_dma_service_summary: Option<GbaMachineDmaServiceSummary>,
        step_collection: GbaMachineStepCollection,
        should_include_quiet_window: bool,
    ) -> Result<(), DolrusError> {
        service_instruction_runtime_boundaries(
            machine,
            machine_step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            instruction_step,
            decoded_handler_kind,
            thumb_load_store_runtime_flush_diagnostic,
            active_cycle_count,
            post_instruction_dma_service_summary,
            step_collection,
            self.quiet_window_mut_if(should_include_quiet_window),
        )
    }
}

pub(super) fn runtime_boundary_candidate(
    cycle_count: Option<u32>,
    reason: GbaMachineRuntimeBoundaryReason,
) -> Option<GbaMachineRuntimeBoundary> {
    cycle_count.map(|cycle_count| GbaMachineRuntimeBoundary::new(cycle_count, reason))
}

pub(super) fn ppu_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    machine.cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Ppu)
}

pub(super) fn audio_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    machine.cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Audio)
}

pub(super) fn timer_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    machine.cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Timer)
}

pub(super) fn serial_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    machine.cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::Serial)
}

pub(super) fn irq_entry_delay_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    machine.cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::IrqDelay)
}

pub(super) fn low_power_wake_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    if machine.arm7tdmi_low_power_state.is_some() && arm7tdmi_low_power_state_wake_condition_is_met(machine)? {
        return Ok(Some(0));
    }

    Ok(None)
}

pub(super) fn audio_mmio_replay_cycles_until_next_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<u32>, DolrusError> {
    machine.cached_runtime_deadline_cycle_count(GbaMachineRuntimeDeadlineSource::AudioMmioReplay)
}

pub(super) fn record_runtime_boundary_candidate(
    next_boundary: &mut Option<GbaMachineRuntimeBoundary>,
    candidate: Option<GbaMachineRuntimeBoundary>,
) {
    let Some(candidate) = candidate else {
        return;
    };

    match next_boundary {
        Some(next_boundary) if candidate.cycle_count > next_boundary.cycle_count => {}
        Some(next_boundary) if candidate.cycle_count == next_boundary.cycle_count => {
            next_boundary.reasons.bitmask |= candidate.reasons.bitmask;
        }
        _ => *next_boundary = Some(candidate),
    }
}

pub(super) fn record_runtime_boundary_source_candidate(
    next_boundary: &mut Option<(GbaMachineRuntimeBoundary, u8)>,
    cycle_count: Option<u32>,
    reason: GbaMachineRuntimeBoundaryReason,
    source: GbaMachineRuntimeDeadlineSource,
) {
    let Some(candidate_cycle_count) = cycle_count else {
        return;
    };

    match next_boundary {
        Some((next_boundary, _)) if candidate_cycle_count > next_boundary.cycle_count => {}
        Some((next_boundary, source_bitmask)) if candidate_cycle_count == next_boundary.cycle_count => {
            next_boundary.reasons.insert(reason);
            *source_bitmask |= source.bitmask();
        }
        _ => {
            *next_boundary = Some((GbaMachineRuntimeBoundary::new(candidate_cycle_count, reason), source.bitmask()));
        }
    }
}

pub(super) fn record_runtime_boundary_source_bitmask_candidate(
    next_boundary: &mut Option<(GbaMachineRuntimeBoundary, u8)>,
    cycle_count: u32,
    source_bitmask: u8,
) {
    if source_bitmask == 0 {
        return;
    }

    let candidate = runtime_boundary_from_cached_sources(cycle_count, source_bitmask);
    match next_boundary {
        Some((next_boundary, _)) if candidate.cycle_count > next_boundary.cycle_count => {}
        Some((next_boundary, cached_source_bitmask)) if candidate.cycle_count == next_boundary.cycle_count => {
            next_boundary.reasons.bitmask |= candidate.reasons.bitmask;
            *cached_source_bitmask |= source_bitmask;
        }
        _ => *next_boundary = Some((candidate, source_bitmask)),
    }
}

pub(super) fn record_live_runtime_boundary_source_candidate(
    machine: &mut GbaMachine,
    next_boundary: &mut Option<(GbaMachineRuntimeBoundary, u8)>,
    cycle_count: Option<u32>,
    reason: GbaMachineRuntimeBoundaryReason,
    source: GbaMachineRuntimeDeadlineSource,
) {
    let Some(candidate_cycle_count) = cycle_count else {
        return;
    };
    let reconciles_boundary = match next_boundary {
        Some((next_boundary, _)) if candidate_cycle_count > next_boundary.cycle_count => false,
        Some((next_boundary, source_bitmask)) if candidate_cycle_count == next_boundary.cycle_count => *source_bitmask & source.bitmask() == 0,
        _ => true,
    };

    record_runtime_boundary_source_candidate(next_boundary, Some(candidate_cycle_count), reason, source);
    if reconciles_boundary {
        if let Some(reconcile_source) = runtime_boundary_live_reconcile_source(source) {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_boundary_live_reconcile(reconcile_source);
        }
    }
}

pub(super) const fn runtime_boundary_live_reconcile_source(
    source: GbaMachineRuntimeDeadlineSource
) -> Option<GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource> {
    match source {
        GbaMachineRuntimeDeadlineSource::Ppu => Some(GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource::Ppu),
        GbaMachineRuntimeDeadlineSource::Audio => Some(GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource::Audio),
        GbaMachineRuntimeDeadlineSource::Timer => Some(GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource::Timer),
        GbaMachineRuntimeDeadlineSource::Serial => Some(GbaMachineArm7tdmiRuntimeBoundaryLiveReconcileSource::Serial),
        GbaMachineRuntimeDeadlineSource::IrqDelay | GbaMachineRuntimeDeadlineSource::AudioMmioReplay => None,
    }
}

pub(super) fn record_live_eventful_runtime_boundary_source_candidates(
    machine: &mut GbaMachine,
    next_boundary: &mut Option<(GbaMachineRuntimeBoundary, u8)>,
) {
    let ppu_cycle_count = machine.ppu_controller.cycles_until_next_phase_edge();
    record_live_runtime_boundary_source_candidate(
        machine,
        next_boundary,
        Some(ppu_cycle_count),
        GbaMachineRuntimeBoundaryReason::PpuPhaseEdge,
        GbaMachineRuntimeDeadlineSource::Ppu,
    );
    let audio_cycle_count = machine.audio_controller.cycles_until_next_eventless_boundary();
    record_live_runtime_boundary_source_candidate(
        machine,
        next_boundary,
        Some(audio_cycle_count),
        GbaMachineRuntimeBoundaryReason::AudioSample,
        GbaMachineRuntimeDeadlineSource::Audio,
    );
    let timer_cycle_count = machine.timer_controller.cycles_until_next_eventless_boundary();
    record_live_runtime_boundary_source_candidate(
        machine,
        next_boundary,
        timer_cycle_count,
        GbaMachineRuntimeBoundaryReason::TimerOverflow,
        GbaMachineRuntimeDeadlineSource::Timer,
    );
    let serial_cycle_count = machine
        .serial_controller
        .cycles_until_next_eventless_boundary_from_local_state();
    record_live_runtime_boundary_source_candidate(
        machine,
        next_boundary,
        serial_cycle_count,
        GbaMachineRuntimeBoundaryReason::SerialTransfer,
        GbaMachineRuntimeDeadlineSource::Serial,
    );
}

pub(super) fn live_due_eventful_runtime_deadline_sources(machine: &GbaMachine) -> u8 {
    let mut due_source_bitmask = 0;
    if machine.ppu_controller.cycles_until_next_phase_edge() == 0 {
        due_source_bitmask |= GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    }
    if machine.audio_controller.cycles_until_next_eventless_boundary() == 0 {
        due_source_bitmask |= GbaMachineRuntimeDeadlineSource::Audio.bitmask();
    }
    if machine.timer_controller.cycles_until_next_eventless_boundary() == Some(0) {
        due_source_bitmask |= GbaMachineRuntimeDeadlineSource::Timer.bitmask();
    }
    if machine
        .serial_controller
        .cycles_until_next_eventless_boundary_from_local_state()
        == Some(0)
    {
        due_source_bitmask |= GbaMachineRuntimeDeadlineSource::Serial.bitmask();
    }

    due_source_bitmask
}

pub(super) fn live_eventless_runtime_advance_is_safe(
    machine: &GbaMachine,
    active_cycle_count: u32,
) -> bool {
    live_eventless_runtime_advance_cycle_count(machine, active_cycle_count) == Some(active_cycle_count)
}

pub(super) fn live_eventless_runtime_advance_cycle_count(
    machine: &GbaMachine,
    requested_cycle_count: u32,
) -> Option<u32> {
    if requested_cycle_count == 0 {
        return Some(0);
    }

    let mut live_boundary_cycle_count = machine
        .ppu_controller
        .cycles_until_next_phase_edge()
        .min(machine.audio_controller.cycles_until_next_eventless_boundary());
    if let Some(timer_cycle_count) = machine.timer_controller.cycles_until_next_eventless_boundary() {
        live_boundary_cycle_count = live_boundary_cycle_count.min(timer_cycle_count);
    }
    if let Some(serial_cycle_count) = machine
        .serial_controller
        .cycles_until_next_eventless_boundary_from_local_state()
    {
        live_boundary_cycle_count = live_boundary_cycle_count.min(serial_cycle_count);
    }

    if live_boundary_cycle_count <= 1 {
        return None;
    }

    Some(requested_cycle_count.min(live_boundary_cycle_count - 1))
}

pub(super) fn cached_runtime_boundary_and_sources(cached_boundary: Option<(u32, u8)>) -> Option<(GbaMachineRuntimeBoundary, u8)> {
    cached_boundary.map(|(cycle_count, source_bitmask)| (runtime_boundary_from_cached_sources(cycle_count, source_bitmask), source_bitmask))
}

pub(super) fn runtime_boundary_from_cached_sources(
    cycle_count: u32,
    source_bitmask: u8,
) -> GbaMachineRuntimeBoundary {
    let mut reasons = GbaMachineRuntimeBoundaryReasonSet::default();
    if source_bitmask & GbaMachineRuntimeDeadlineSource::Ppu.bitmask() != 0 {
        reasons.insert(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge);
    }
    if source_bitmask & GbaMachineRuntimeDeadlineSource::Audio.bitmask() != 0 {
        reasons.insert(GbaMachineRuntimeBoundaryReason::AudioSample);
    }
    if source_bitmask & GbaMachineRuntimeDeadlineSource::Timer.bitmask() != 0 {
        reasons.insert(GbaMachineRuntimeBoundaryReason::TimerOverflow);
    }
    if source_bitmask & GbaMachineRuntimeDeadlineSource::Serial.bitmask() != 0 {
        reasons.insert(GbaMachineRuntimeBoundaryReason::SerialTransfer);
    }
    if source_bitmask & GbaMachineRuntimeDeadlineSource::IrqDelay.bitmask() != 0 {
        reasons.insert(GbaMachineRuntimeBoundaryReason::IrqEntryDeadline);
    }
    if source_bitmask & GbaMachineRuntimeDeadlineSource::AudioMmioReplay.bitmask() != 0 {
        reasons.insert(GbaMachineRuntimeBoundaryReason::AudioMmioReplayWrite);
    }

    GbaMachineRuntimeBoundary { cycle_count, reasons }
}

pub(super) fn eventful_runtime_boundary_and_sources(machine: &mut GbaMachine) -> Result<Option<(GbaMachineRuntimeBoundary, u8)>, DolrusError> {
    match machine.cached_eventful_runtime_boundary() {
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Uncached => {}
        cached_boundary => {
            let mut next_boundary_and_sources = cached_runtime_boundary_and_sources(cached_boundary.boundary());
            record_live_eventful_runtime_boundary_source_candidates(machine, &mut next_boundary_and_sources);
            machine.set_cached_eventful_runtime_boundary(
                next_boundary_and_sources
                    .as_ref()
                    .map(|(boundary, source_bitmask)| (boundary.cycle_count, *source_bitmask)),
            );
            return Ok(next_boundary_and_sources);
        }
    }

    let mut next_boundary_and_sources = None;
    record_runtime_boundary_source_candidate(
        &mut next_boundary_and_sources,
        ppu_cycles_until_next_runtime_boundary(machine)?,
        GbaMachineRuntimeBoundaryReason::PpuPhaseEdge,
        GbaMachineRuntimeDeadlineSource::Ppu,
    );
    record_runtime_boundary_source_candidate(
        &mut next_boundary_and_sources,
        audio_cycles_until_next_runtime_boundary(machine)?,
        GbaMachineRuntimeBoundaryReason::AudioSample,
        GbaMachineRuntimeDeadlineSource::Audio,
    );
    record_runtime_boundary_source_candidate(
        &mut next_boundary_and_sources,
        timer_cycles_until_next_runtime_boundary(machine)?,
        GbaMachineRuntimeBoundaryReason::TimerOverflow,
        GbaMachineRuntimeDeadlineSource::Timer,
    );
    record_runtime_boundary_source_candidate(
        &mut next_boundary_and_sources,
        serial_cycles_until_next_runtime_boundary(machine)?,
        GbaMachineRuntimeBoundaryReason::SerialTransfer,
        GbaMachineRuntimeDeadlineSource::Serial,
    );

    machine.set_cached_eventful_runtime_boundary(
        next_boundary_and_sources
            .as_ref()
            .map(|(boundary, source_bitmask)| (boundary.cycle_count, *source_bitmask)),
    );
    Ok(next_boundary_and_sources)
}

pub(super) fn next_eventless_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<GbaMachineRuntimeBoundary>, DolrusError> {
    Ok(eventful_runtime_boundary_and_sources(machine)?.map(|(boundary, _)| boundary))
}

pub(super) fn cached_or_refreshed_eventful_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<(u32, u8)>, DolrusError> {
    Ok(eventful_runtime_boundary_and_sources(machine)?.map(|(boundary, source_bitmask)| (boundary.cycle_count, source_bitmask)))
}

pub(super) fn next_non_low_power_scheduler_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<GbaMachineRuntimeBoundary>, DolrusError> {
    match machine.cached_non_low_power_scheduler_runtime_boundary() {
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Uncached => {}
        cached_boundary => {
            let mut next_boundary_and_sources = cached_runtime_boundary_and_sources(cached_boundary.boundary());
            record_live_eventful_runtime_boundary_source_candidates(machine, &mut next_boundary_and_sources);
            machine.set_cached_non_low_power_scheduler_runtime_boundary(
                next_boundary_and_sources
                    .as_ref()
                    .map(|(boundary, source_bitmask)| (boundary.cycle_count, *source_bitmask)),
            );
            return Ok(next_boundary_and_sources.map(|(boundary, _)| boundary));
        }
    }

    let mut next_boundary_and_sources = None;
    if let Some((cycle_count, source_bitmask)) = cached_or_refreshed_eventful_runtime_boundary(machine)? {
        record_runtime_boundary_source_bitmask_candidate(&mut next_boundary_and_sources, cycle_count, source_bitmask);
    }
    record_runtime_boundary_source_candidate(
        &mut next_boundary_and_sources,
        irq_entry_delay_cycles_until_next_runtime_boundary(machine)?,
        GbaMachineRuntimeBoundaryReason::IrqEntryDeadline,
        GbaMachineRuntimeDeadlineSource::IrqDelay,
    );
    record_runtime_boundary_source_candidate(
        &mut next_boundary_and_sources,
        audio_mmio_replay_cycles_until_next_runtime_boundary(machine)?,
        GbaMachineRuntimeBoundaryReason::AudioMmioReplayWrite,
        GbaMachineRuntimeDeadlineSource::AudioMmioReplay,
    );

    machine.set_cached_non_low_power_scheduler_runtime_boundary(
        next_boundary_and_sources
            .as_ref()
            .map(|(boundary, source_bitmask)| (boundary.cycle_count, *source_bitmask)),
    );

    Ok(next_boundary_and_sources.map(|(boundary, _)| boundary))
}

#[cfg(test)]
pub(super) fn next_scheduler_runtime_boundary(machine: &mut GbaMachine) -> Result<Option<GbaMachineRuntimeBoundary>, DolrusError> {
    let mut next_boundary = next_non_low_power_scheduler_runtime_boundary(machine)?;
    record_runtime_boundary_candidate(
        &mut next_boundary,
        runtime_boundary_candidate(
            low_power_wake_cycles_until_next_runtime_boundary(machine)?,
            GbaMachineRuntimeBoundaryReason::LowPowerWake,
        ),
    );

    Ok(next_boundary)
}

pub(super) fn machine_local_runtime_quiet_window(
    machine: &mut GbaMachine,
    max_cycle_count: u32,
) -> Result<GbaMachineLocalQuietWindowProof, DolrusError> {
    machine
        .arm7tdmi_performance_counters
        .record_runtime_quiet_window_query();
    if max_cycle_count == 0 {
        return Ok(GbaMachineLocalQuietWindowProof::capped_by_request(0));
    }

    let mut next_boundary = next_non_low_power_scheduler_runtime_boundary(machine)?;
    record_runtime_boundary_candidate(
        &mut next_boundary,
        runtime_boundary_candidate(
            low_power_wake_cycles_until_next_runtime_boundary(machine)?,
            GbaMachineRuntimeBoundaryReason::LowPowerWake,
        ),
    );

    let Some(next_boundary) = next_boundary else {
        return Ok(GbaMachineLocalQuietWindowProof::capped_by_request(max_cycle_count));
    };
    if next_boundary.cycle_count <= max_cycle_count {
        if next_boundary.reasons.contains_scheduler_only_runtime_boundary() {
            machine
                .arm7tdmi_performance_counters
                .record_scheduler_only_runtime_boundary();
        }
        return Ok(GbaMachineLocalQuietWindowProof::stopped_by_boundary(next_boundary));
    }

    Ok(GbaMachineLocalQuietWindowProof::capped_by_request(max_cycle_count))
}
