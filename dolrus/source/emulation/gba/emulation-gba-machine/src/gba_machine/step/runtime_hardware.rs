use super::*;

pub(super) fn step_runtime_hardware_chunk(
    machine: &mut GbaMachine,
    active_cycle_count: u32,
) -> Result<GbaMachineRuntimeHardwareStep, DolrusError> {
    let (timer_step_chunk, audio_step_chunk) = {
        let register_bank = machine.memory_map.io_register_bank_mut()?;
        let timer_step_chunk = machine.timer_controller.step_into_scratch(
            register_bank,
            active_cycle_count,
            &mut machine.runtime_scratch.runtime_timer_overflow_cycle_counts,
        )?;
        let (timer_overflow_cycle_counts, runtime_audio_stereo_sample_scratch) = machine.runtime_scratch.runtime_step_timer_and_audio_scratch();
        let audio_step_chunk = machine.audio_controller.step_cycles_into_scratch(
            register_bank,
            active_cycle_count,
            timer_step_chunk,
            timer_overflow_cycle_counts,
            runtime_audio_stereo_sample_scratch,
        )?;

        (timer_step_chunk, audio_step_chunk)
    };
    let ppu_runtime_step_outcome = step_ppu_and_capture_visible_frame(machine, active_cycle_count)?;
    let serial_step_outcome = machine
        .serial_controller
        .step_local_transfer_cycles_from_local_state(active_cycle_count);

    let runtime_hardware_step = GbaMachineRuntimeHardwareStep::new(
        active_cycle_count,
        timer_step_chunk,
        audio_step_chunk,
        ppu_runtime_step_outcome,
        serial_step_outcome,
    );
    machine.consume_runtime_hardware_chunk_deadline_cycles(active_cycle_count, serviced_eventful_runtime_deadline_sources_for_chunk(&runtime_hardware_step));

    Ok(runtime_hardware_step)
}

pub(super) fn service_exact_runtime_boundary_cycle(
    machine: &mut GbaMachine,
    mut boundary_reasons: GbaMachineRuntimeBoundaryReasonSet,
    remaining_cycles_after_boundary: u32,
    collect_dma_service_diagnostics: bool,
) -> Result<GbaMachineRuntimeHardwareStep, DolrusError> {
    const BOUNDARY_SERVICE_CYCLE_COUNT: u32 = 1;

    if machine.ppu_controller.cycles_until_next_phase_edge() <= BOUNDARY_SERVICE_CYCLE_COUNT {
        boundary_reasons.insert(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge);
    }
    if machine.audio_controller.cycles_until_next_eventless_boundary() <= BOUNDARY_SERVICE_CYCLE_COUNT {
        boundary_reasons.insert(GbaMachineRuntimeBoundaryReason::AudioSample);
    }
    if machine
        .timer_controller
        .cycles_until_next_eventless_boundary()
        .is_some_and(|cycle_count| cycle_count <= BOUNDARY_SERVICE_CYCLE_COUNT)
    {
        boundary_reasons.insert(GbaMachineRuntimeBoundaryReason::TimerOverflow);
    }
    let timer_boundary = boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::TimerOverflow);
    let timer_or_audio_boundary = timer_boundary || boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::AudioSample);
    let timer_step_chunk = {
        let register_bank = machine.memory_map.io_register_bank_mut()?;
        if timer_boundary {
            machine.timer_controller.step_into_scratch(
                register_bank,
                BOUNDARY_SERVICE_CYCLE_COUNT,
                &mut machine.runtime_scratch.runtime_timer_overflow_cycle_counts,
            )?
        } else {
            machine
                .timer_controller
                .step_eventlessly(register_bank, BOUNDARY_SERVICE_CYCLE_COUNT)?;
            GbaTimerStepChunk::default()
        }
    };
    let timer_overflow_irq_delay_handled_counts_at_exact_boundary = if timer_boundary {
        consume_exact_timer_overflow_cycles_if_irq_delay_was_newly_armed(machine, timer_step_chunk, remaining_cycles_after_boundary)?
    } else {
        [0; GBA_TIMER_COUNT]
    };
    let audio_step_chunk = {
        let register_bank = machine.memory_map.io_register_bank_mut()?;
        if timer_or_audio_boundary {
            let (timer_overflow_cycle_counts, runtime_audio_stereo_sample_scratch) = machine.runtime_scratch.runtime_step_timer_and_audio_scratch();
            machine.audio_controller.step_cycles_into_scratch(
                register_bank,
                BOUNDARY_SERVICE_CYCLE_COUNT,
                timer_step_chunk,
                timer_overflow_cycle_counts,
                runtime_audio_stereo_sample_scratch,
            )?
        } else {
            machine
                .audio_controller
                .step_eventlessly(register_bank, BOUNDARY_SERVICE_CYCLE_COUNT)?;
            GbaAudioTimerStepChunk::default()
        }
    };
    let (ppu_runtime_step_outcome, ppu_dma_boundary_summary) = if boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge) {
        let irq_delay_was_inactive = machine.arm7tdmi_irq_entry_delay_remaining_cycles.is_none();
        let ppu_runtime_step_outcome = step_ppu_and_capture_visible_frame(machine, BOUNDARY_SERVICE_CYCLE_COUNT)?;
        let ppu_step_outcome = ppu_runtime_step_outcome.ppu_step_outcome;
        if remaining_cycles_after_boundary != 0 {
            if irq_delay_was_inactive
                && machine.arm7tdmi_irq_entry_delay_remaining_cycles.is_some()
                && (ppu_step_outcome.hblank_start_count() != 0 || ppu_step_outcome.vblank_entry_count() != 0 || ppu_step_outcome.vcounter_match_count() != 0)
            {
                consume_arm7tdmi_irq_entry_delay_cycles(machine, remaining_cycles_after_boundary);
            }
        }

        let ppu_dma_boundary_summary = request_ppu_edge_dma_at_exact_boundary(
            machine,
            ppu_runtime_step_outcome,
            remaining_cycles_after_boundary,
            collect_dma_service_diagnostics,
        )?;

        (ppu_runtime_step_outcome, ppu_dma_boundary_summary)
    } else {
        machine
            .ppu_controller
            .advance_cycles_without_phase_edge(BOUNDARY_SERVICE_CYCLE_COUNT)?;
        (GbaMachinePpuRuntimeStepOutcome::default(), GbaMachinePpuDmaBoundarySummary::default())
    };
    let serial_step_outcome = service_serial_at_exact_runtime_boundary(machine, boundary_reasons, BOUNDARY_SERVICE_CYCLE_COUNT)?;
    machine.consume_exact_runtime_boundary_cycle(serviced_eventful_runtime_deadline_sources(boundary_reasons));

    Ok(GbaMachineRuntimeHardwareStep::new(
        BOUNDARY_SERVICE_CYCLE_COUNT,
        timer_step_chunk,
        audio_step_chunk,
        ppu_runtime_step_outcome,
        serial_step_outcome,
    )
    .with_ppu_dma_boundary_summary(ppu_dma_boundary_summary)
    .with_timer_overflow_irq_delay_handled_counts_at_exact_boundary(timer_overflow_irq_delay_handled_counts_at_exact_boundary))
}

pub(super) fn service_serial_at_exact_runtime_boundary(
    machine: &mut GbaMachine,
    boundary_reasons: GbaMachineRuntimeBoundaryReasonSet,
    boundary_service_cycle_count: u32,
) -> Result<GbaSerialStepOutcome, DolrusError> {
    if !boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::SerialTransfer)
        && machine
            .serial_controller
            .advance_local_transfer_cycles_eventlessly(boundary_service_cycle_count)
    {
        return Ok(GbaSerialStepOutcome::default());
    }

    Ok(machine
        .serial_controller
        .step_local_transfer_cycles_from_local_state(boundary_service_cycle_count))
}

pub(super) fn serviced_eventful_runtime_deadline_sources(boundary_reasons: GbaMachineRuntimeBoundaryReasonSet) -> u8 {
    let mut serviced_source_bitmask = 0;
    if boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::PpuPhaseEdge) {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    }
    if boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::AudioSample) || boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::TimerOverflow) {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Audio.bitmask();
    }
    if boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::TimerOverflow) {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Timer.bitmask();
    }
    if boundary_reasons.contains(GbaMachineRuntimeBoundaryReason::SerialTransfer) {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Serial.bitmask();
    }

    serviced_source_bitmask
}

pub(super) fn serviced_eventful_runtime_deadline_sources_for_chunk(chunk: &GbaMachineRuntimeHardwareStep) -> u8 {
    let mut serviced_source_bitmask = 0;
    if !chunk.ppu_runtime_step_outcome.is_eventless() {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    }
    if !chunk.timer_step_chunk.is_eventless() {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Timer.bitmask();
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Audio.bitmask();
    }
    if !chunk.audio_step_chunk.is_eventless() {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Audio.bitmask();
    }
    if chunk.serial_step_outcome.advanced_transfer() || chunk.serial_step_outcome.transfer_ready_to_finish() {
        serviced_source_bitmask |= GbaMachineRuntimeDeadlineSource::Serial.bitmask();
    }

    serviced_source_bitmask
}

pub(super) fn exact_eventless_runtime_boundary_if_due(machine: &mut GbaMachine) -> Result<Option<GbaMachineRuntimeBoundary>, DolrusError> {
    match machine.cached_eventful_runtime_boundary() {
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Uncached => {}
        cached_boundary => {
            let Some((cycle_count, due_eventful_source_bitmask)) = cached_boundary.boundary() else {
                return Ok(None);
            };
            if cycle_count != 0 {
                let live_due_eventful_source_bitmask = live_due_eventful_runtime_deadline_sources(machine);
                if live_due_eventful_source_bitmask != 0 {
                    publish_due_runtime_boundary_caches(machine, live_due_eventful_source_bitmask)?;
                    return Ok(Some(runtime_boundary_from_cached_sources(0, live_due_eventful_source_bitmask)));
                }
                return Ok(None);
            }

            publish_due_runtime_boundary_caches(machine, due_eventful_source_bitmask)?;
            return Ok(Some(runtime_boundary_from_cached_sources(0, due_eventful_source_bitmask)));
        }
    }

    let mut due_eventful_source_bitmask = 0;
    if ppu_cycles_until_next_runtime_boundary(machine)? == Some(0) {
        due_eventful_source_bitmask |= GbaMachineRuntimeDeadlineSource::Ppu.bitmask();
    }
    if audio_cycles_until_next_runtime_boundary(machine)? == Some(0) {
        due_eventful_source_bitmask |= GbaMachineRuntimeDeadlineSource::Audio.bitmask();
    }
    if timer_cycles_until_next_runtime_boundary(machine)? == Some(0) {
        due_eventful_source_bitmask |= GbaMachineRuntimeDeadlineSource::Timer.bitmask();
    }
    if serial_cycles_until_next_runtime_boundary(machine)? == Some(0) {
        due_eventful_source_bitmask |= GbaMachineRuntimeDeadlineSource::Serial.bitmask();
    }

    if due_eventful_source_bitmask == 0 {
        return Ok(None);
    }

    publish_due_runtime_boundary_caches(machine, due_eventful_source_bitmask)?;
    Ok(Some(runtime_boundary_from_cached_sources(0, due_eventful_source_bitmask)))
}

pub(super) fn exact_eventless_runtime_boundary_is_due(machine: &mut GbaMachine) -> Result<bool, DolrusError> {
    Ok(exact_eventless_runtime_boundary_if_due(machine)?.is_some())
}

pub(super) fn publish_due_runtime_boundary_caches(
    machine: &mut GbaMachine,
    due_eventful_source_bitmask: u8,
) -> Result<(), DolrusError> {
    let mut due_scheduler_source_bitmask = due_eventful_source_bitmask;
    if irq_entry_delay_cycles_until_next_runtime_boundary(machine)? == Some(0) {
        due_scheduler_source_bitmask |= GbaMachineRuntimeDeadlineSource::IrqDelay.bitmask();
    }
    if audio_mmio_replay_cycles_until_next_runtime_boundary(machine)? == Some(0) {
        due_scheduler_source_bitmask |= GbaMachineRuntimeDeadlineSource::AudioMmioReplay.bitmask();
    }

    machine.set_cached_eventful_runtime_boundary(Some((0, due_eventful_source_bitmask)));
    machine.set_cached_non_low_power_scheduler_runtime_boundary(Some((0, due_scheduler_source_bitmask)));
    Ok(())
}

pub(super) fn resolve_eventless_runtime_advance_cycle_count(
    machine: &mut GbaMachine,
    active_cycle_count: u32,
) -> Result<Option<u32>, DolrusError> {
    if active_cycle_count == 0 {
        return Ok(Some(0));
    }
    match machine.cached_eventful_runtime_boundary() {
        GbaMachineRuntimeDeadlineBoundaryCacheEntry::Uncached => {}
        cached_boundary => {
            return resolve_cached_eventless_runtime_advance_cycle_count(machine, active_cycle_count, cached_boundary.boundary());
        }
    }
    // Guard exact-now hardware edges even if a cached positive deadline was left behind by a
    // yet-to-be-audited mutation path. This keeps the eventless fast path conservative while
    // Phase 2 finishes tightening invalidation coverage.
    if exact_eventless_runtime_boundary_is_due(machine)? {
        return Ok(None);
    }

    let Some(next_boundary) = next_eventless_runtime_boundary(machine)? else {
        return Ok(Some(active_cycle_count));
    };
    if next_boundary.cycle_count <= 1 {
        return Ok(None);
    }

    Ok(Some(active_cycle_count.min(next_boundary.cycle_count - 1)))
}

pub(super) fn resolve_cached_eventless_runtime_advance_cycle_count(
    machine: &mut GbaMachine,
    active_cycle_count: u32,
    cached_boundary: Option<(u32, u8)>,
) -> Result<Option<u32>, DolrusError> {
    let mut current_boundary_and_sources = cached_runtime_boundary_and_sources(cached_boundary);
    record_live_eventful_runtime_boundary_source_candidates(machine, &mut current_boundary_and_sources);
    let Some((current_boundary, source_bitmask)) = current_boundary_and_sources else {
        return Ok(Some(active_cycle_count));
    };
    let cycle_count = current_boundary.cycle_count;
    machine.set_cached_eventful_runtime_boundary(Some((cycle_count, source_bitmask)));
    if cycle_count == 0 {
        publish_due_runtime_boundary_caches(machine, source_bitmask)?;
        return Ok(None);
    }
    if cycle_count == 1 {
        return Ok(None);
    }

    Ok(Some(active_cycle_count.min(cycle_count - 1)))
}

pub(super) fn advance_eventless_runtime_cycles(
    machine: &mut GbaMachine,
    active_cycle_count: u32,
) -> Result<(), DolrusError> {
    {
        let register_bank = machine.memory_map.io_register_bank_mut()?;
        machine
            .timer_controller
            .step_eventlessly(register_bank, active_cycle_count)?;
        machine
            .audio_controller
            .step_eventlessly(register_bank, active_cycle_count)?;
    }
    machine
        .ppu_controller
        .advance_cycles_without_phase_edge(active_cycle_count)?;
    machine.consume_eventless_runtime_deadline_cycles(active_cycle_count);

    Ok(())
}

#[cfg(test)]
pub(super) fn try_advance_runtime_eventlessly(
    machine: &mut GbaMachine,
    active_cycle_count: u32,
) -> Result<bool, DolrusError> {
    let Some(eventless_advance_cycle_count) = resolve_eventless_runtime_advance_cycle_count(machine, active_cycle_count)? else {
        return Ok(false);
    };
    if eventless_advance_cycle_count != active_cycle_count {
        return Ok(false);
    }

    advance_eventless_runtime_cycles(machine, active_cycle_count)?;
    Ok(true)
}

pub(super) fn request_audio_dma_refills(
    machine: &mut GbaMachine,
    audio_step_outcome: crate::gba_machine_step_outcome::GbaMachineAudioStepOutcomeView<'_>,
    collect_dma_service_diagnostics: bool,
) -> Result<GbaMachineAudioDmaRequestSummary, DolrusError> {
    let audio_dma_bindings = machine.audio_dma_bindings;
    let audio_dma_request_outcome = {
        let dma_controller = &mut machine.dma_controller;
        let memory_map = &machine.memory_map;
        request_special_audio_dma_refills(dma_controller, memory_map, audio_dma_bindings, audio_step_outcome)?
    };
    let audio_dma_activation_count = audio_dma_request_outcome.activation_count();

    let dma_service_summary = if audio_dma_activation_count == 0 {
        GbaMachineDmaServiceSummary::default()
    } else {
        machine
            .service_all_pending_dma_transfers_with_trigger_summary_and_diagnostics(GbaMachineDmaServiceTrigger::AudioFifo, collect_dma_service_diagnostics)?
    };

    Ok(GbaMachineAudioDmaRequestSummary {
        activation_count: audio_dma_activation_count,
        dma_service_summary,
        first_post_trigger_cycle_count: audio_dma_request_outcome.first_activation_post_trigger_cycle_marker(),
    })
}

pub(super) fn request_dma_timing(
    machine: &mut GbaMachine,
    timing: GbaDmaTransferTiming,
    trigger_count: u32,
    collect_dma_service_diagnostics: bool,
) -> Result<(u32, GbaMachineDmaServiceSummary), DolrusError> {
    if trigger_count == 0 {
        return Ok((0, GbaMachineDmaServiceSummary::default()));
    }

    let mut activation_count = 0;
    let mut dma_service_summary = GbaMachineDmaServiceSummary::default();
    let service_trigger = match timing {
        GbaDmaTransferTiming::HBlank => GbaMachineDmaServiceTrigger::HBlank,
        GbaDmaTransferTiming::VBlank => GbaMachineDmaServiceTrigger::VBlank,
        GbaDmaTransferTiming::Immediate | GbaDmaTransferTiming::Special => GbaMachineDmaServiceTrigger::ImmediatePending,
    };

    for _trigger_index in 0..trigger_count {
        let register_bank = machine.memory_map.io_register_bank()?;
        let activated_any_channel = machine.dma_controller.request_timing(register_bank, timing)?;

        if !activated_any_channel {
            continue;
        }

        activation_count += 1;
        dma_service_summary.accumulate_with_diagnostics(
            machine.service_all_pending_dma_transfers_with_trigger_summary_and_diagnostics(service_trigger, collect_dma_service_diagnostics)?,
            collect_dma_service_diagnostics,
        )?;
    }

    Ok((activation_count, dma_service_summary))
}

pub(super) fn request_ppu_edge_dma_at_exact_boundary(
    machine: &mut GbaMachine,
    ppu_runtime_step_outcome: GbaMachinePpuRuntimeStepOutcome,
    remaining_cycles_after_boundary: u32,
    collect_dma_service_diagnostics: bool,
) -> Result<GbaMachinePpuDmaBoundarySummary, DolrusError> {
    let hblank_trigger_count = ppu_runtime_step_outcome.ppu_step_outcome.hblank_start_count();
    let mut first_hblank_post_edge_cycle_count = ppu_runtime_step_outcome.first_hblank_post_edge_cycle_count;
    if hblank_trigger_count != 0 {
        first_hblank_post_edge_cycle_count.set_max(remaining_cycles_after_boundary);
    }
    let (hblank_activation_count, hblank_dma_service_summary) = request_dma_timing_and_consume_post_trigger_cycles(
        machine,
        GbaDmaTransferTiming::HBlank,
        hblank_trigger_count,
        first_hblank_post_edge_cycle_count,
        collect_dma_service_diagnostics,
    )?;
    let vblank_trigger_count = ppu_runtime_step_outcome.ppu_step_outcome.vblank_entry_count();
    let mut first_vblank_post_edge_cycle_count = ppu_runtime_step_outcome.first_vblank_post_edge_cycle_count;
    if vblank_trigger_count != 0 {
        first_vblank_post_edge_cycle_count.set_max(remaining_cycles_after_boundary);
    }
    let (vblank_activation_count, vblank_dma_service_summary) = request_dma_timing_and_consume_post_trigger_cycles(
        machine,
        GbaDmaTransferTiming::VBlank,
        vblank_trigger_count,
        first_vblank_post_edge_cycle_count,
        collect_dma_service_diagnostics,
    )?;
    let mut dma_service_summary = GbaMachineDmaServiceSummary::default();
    dma_service_summary.accumulate_with_diagnostics(hblank_dma_service_summary, collect_dma_service_diagnostics)?;
    dma_service_summary.accumulate_with_diagnostics(vblank_dma_service_summary, collect_dma_service_diagnostics)?;

    Ok(GbaMachinePpuDmaBoundarySummary {
        dma_service_summary,
        hblank_activation_count,
        hblank_trigger_count,
        vblank_activation_count,
        vblank_trigger_count,
    })
}

pub(super) fn step_ppu_and_capture_visible_frame(
    machine: &mut GbaMachine,
    elapsed_cycles: u32,
) -> Result<GbaMachinePpuRuntimeStepOutcome, DolrusError> {
    let mut remaining_cycles = elapsed_cycles;
    let mut total_step_outcome = GbaMachinePpuRuntimeStepOutcome::default();

    while remaining_cycles != 0 {
        let cycles_until_next_phase_edge = machine.ppu_controller.cycles_until_next_phase_edge();
        let ppu_step_cycles = remaining_cycles.min(cycles_until_next_phase_edge);
        let ppu_step_outcome = {
            let register_bank = machine.memory_map.io_register_bank_mut()?;
            if cycles_until_next_phase_edge == 0 {
                machine.ppu_controller.service_due_phase_edge(register_bank)?
            } else {
                machine.ppu_controller.step(register_bank, ppu_step_cycles)?
            }
        };

        if ppu_step_outcome.hblank_start_count() != 0 {
            machine.capture_current_visible_scanline()?;
        }
        if ppu_step_outcome.vblank_entry_count() != 0 {
            machine.latch_completed_visible_frame()?;
            let vblank_interrupt_will_not_reach_the_no_bios_irq_handler = machine.memory_map.with_io_register_bank(|register_bank| {
                let vblank_interrupt_mask = GbaInterruptKind::VBlank.bit_mask();
                Ok(register_bank.interrupt_enable() & vblank_interrupt_mask == 0 || register_bank.interrupt_request() & vblank_interrupt_mask == 0)
            })?;
            if vblank_interrupt_will_not_reach_the_no_bios_irq_handler {
                machine.complete_pending_no_bios_intr_wait_from_requested_interrupt(GbaInterruptKind::VBlank.bit_mask())?;
            }
        }
        if ppu_step_outcome.frame_start_count() != 0 {
            machine.clear_visible_frame();
        }

        if cycles_until_next_phase_edge != 0 {
            remaining_cycles -= ppu_step_cycles;
        }
        total_step_outcome.record_ppu_phase_step(ppu_step_outcome, remaining_cycles);
        consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed_by_ppu(machine, ppu_step_outcome, remaining_cycles)?;
    }

    Ok(total_step_outcome)
}

pub(super) fn request_dma_timing_and_consume_post_trigger_cycles(
    machine: &mut GbaMachine,
    timing: GbaDmaTransferTiming,
    trigger_count: u32,
    first_post_trigger_cycle_count: ZeroIsNoneU32,
    collect_dma_service_diagnostics: bool,
) -> Result<(u32, GbaMachineDmaServiceSummary), DolrusError> {
    let (activation_count, dma_service_summary) = request_dma_timing(machine, timing, trigger_count, collect_dma_service_diagnostics)?;
    if activation_count != 0 {
        if let Some(first_post_trigger_cycle_count) = first_post_trigger_cycle_count.get() {
            consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed(machine, first_post_trigger_cycle_count)?;
        } else {
            synchronize_arm7tdmi_irq_entry_delay(machine)?;
        }
    }

    Ok((activation_count, dma_service_summary))
}

pub(super) fn consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed_by_ppu(
    machine: &mut GbaMachine,
    ppu_step_outcome: GbaPpuStepOutcome,
    remaining_cycles_after_phase_edge: u32,
) -> Result<(), DolrusError> {
    if ppu_step_outcome.hblank_start_count() == 0 && ppu_step_outcome.vblank_entry_count() == 0 && ppu_step_outcome.vcounter_match_count() == 0 {
        return Ok(());
    }

    consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed(machine, remaining_cycles_after_phase_edge)
}

pub(super) fn consume_exact_timer_overflow_cycles_if_irq_delay_was_newly_armed(
    machine: &mut GbaMachine,
    timer_step_chunk: GbaTimerStepChunk,
    remaining_cycles_after_boundary: u32,
) -> Result<[u32; GBA_TIMER_COUNT], DolrusError> {
    if !timer_step_chunk.any_overflowed() {
        return Ok([0; GBA_TIMER_COUNT]);
    }

    let handled_timer_overflow_counts = {
        let mut handled_timer_overflow_counts = [0; GBA_TIMER_COUNT];
        let interrupt_enable_mask = machine.memory_map.io_register_bank()?.interrupt_enable();
        let timer_overflow_cycle_counts = machine.runtime_scratch.runtime_timer_overflow_cycle_counts();
        for timer_id in GbaTimerId::ALL {
            if interrupt_enable_mask & timer_id.interrupt_kind().bit_mask() == 0 {
                continue;
            }
            let overflow_post_event_cycle_counts = timer_step_chunk.overflow_post_event_cycle_counts(timer_overflow_cycle_counts, timer_id);
            if !overflow_post_event_cycle_counts.is_empty() {
                handled_timer_overflow_counts[timer_id.index()] = overflow_post_event_cycle_counts.len() as u32;
            }
        }

        handled_timer_overflow_counts
    };
    if handled_timer_overflow_counts
        .iter()
        .all(|handled_timer_overflow_count| *handled_timer_overflow_count == 0)
    {
        return Ok([0; GBA_TIMER_COUNT]);
    }

    consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed(machine, remaining_cycles_after_boundary)?;
    Ok(handled_timer_overflow_counts)
}

pub(super) fn consume_post_timer_overflow_cycles_if_irq_delay_was_newly_armed(
    machine: &mut GbaMachine,
    arm7tdmi_step_summary: &GbaMachineArm7tdmiStepSummary,
) -> Result<(), DolrusError> {
    let interrupt_enable_mask = machine.memory_map.io_register_bank()?.interrupt_enable();
    let mut first_post_overflow_cycle_count = ZeroIsNoneU32::none();
    for timer_id in GbaTimerId::ALL {
        if interrupt_enable_mask & timer_id.interrupt_kind().bit_mask() == 0 {
            continue;
        }

        if let Some(timer_post_overflow_cycle_count) = arm7tdmi_step_summary.first_timer_overflow_post_event_cycle_count(timer_id) {
            first_post_overflow_cycle_count.set_max(timer_post_overflow_cycle_count);
        }
    }

    if let Some(first_post_overflow_cycle_count) = first_post_overflow_cycle_count.get() {
        consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed(machine, first_post_overflow_cycle_count)?;
    }

    Ok(())
}

pub(super) fn consume_post_non_cpu_event_cycles_if_irq_delay_was_newly_armed(
    machine: &mut GbaMachine,
    remaining_cycles_after_event: u32,
) -> Result<(), DolrusError> {
    // The CPU budget was already consumed for this coarse machine step, so late hardware IRQs need to
    // debit the cycles that elapsed after their own edge before the next `step()` begins.
    let irq_delay_was_inactive = machine.arm7tdmi_irq_entry_delay_remaining_cycles.is_none();
    synchronize_arm7tdmi_irq_entry_delay(machine)?;
    if irq_delay_was_inactive && machine.arm7tdmi_irq_entry_delay_remaining_cycles.is_some() {
        consume_arm7tdmi_irq_entry_delay_cycles(machine, remaining_cycles_after_event);
    }

    Ok(())
}
