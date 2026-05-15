use super::*;

pub(super) fn record_machine_active_cycles(
    step_outcome: &mut GbaMachineArm7tdmiStepSummary,
    additional_active_cycle_count: u32,
) -> Result<(), DolrusError> {
    step_outcome.machine_active_cycle_count = step_outcome
        .machine_active_cycle_count
        .checked_add(additional_active_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI active cycle count overflowed during machine stepping"))?;

    Ok(())
}

pub(super) fn consume_machine_active_cycles(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineArm7tdmiStepSummary,
    additional_active_cycle_count: u32,
) -> Result<(), DolrusError> {
    record_machine_active_cycles(step_outcome, additional_active_cycle_count)?;
    advance_machine_elapsed_cycles(machine, additional_active_cycle_count)?;
    consume_arm7tdmi_irq_entry_delay_cycles(machine, additional_active_cycle_count);

    Ok(())
}

pub(super) fn elapsed_active_cycle_count_through_event(
    active_cycle_count_before_chunk: u32,
    chunk_active_cycle_count: u32,
    remaining_active_cycle_count_after_event: u32,
    overflow_message: &str,
) -> Result<u32, DolrusError> {
    let elapsed_active_cycle_count_within_chunk = chunk_active_cycle_count
        .checked_sub(remaining_active_cycle_count_after_event)
        .ok_or_else(|| DolrusError::new("gba machine event cycle count underflowed within a runtime chunk"))?;
    active_cycle_count_before_chunk
        .checked_add(elapsed_active_cycle_count_within_chunk)
        .ok_or_else(|| DolrusError::new(overflow_message))
}

pub(super) fn advance_machine_elapsed_cycles(
    machine: &mut GbaMachine,
    elapsed_cycles: u32,
) -> Result<(), DolrusError> {
    if machine.memory_map.advance_cartridge_cycles(elapsed_cycles)? {
        machine.clear_machine_owned_game_pak_runtime_fetch_state_preserving_static_imports();
    }

    Ok(())
}

pub(super) fn instruction_is_runtime_prebatchable_candidate(cached_decoded_instruction: Option<CachedDecodedInstruction>) -> bool {
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return false;
    };
    if decoded_instruction.flags.writes_program_counter_candidate()
        || decoded_instruction.flags.control_transfer_candidate()
        || decoded_instruction.flags.hle_software_interrupt_candidate()
        || decoded_instruction.flags.slow_path_required()
    {
        return false;
    }

    matches!(
        decoded_instruction.handler_kind,
        DecodedHandlerKind::ArmMultiply
            | DecodedHandlerKind::ArmProgramStatusTransfer
            | DecodedHandlerKind::ArmDataProcessingImmediate
            | DecodedHandlerKind::ArmDataProcessingRegister
            | DecodedHandlerKind::ThumbRegisterOperation
            | DecodedHandlerKind::ThumbAddressOperation
            | DecodedHandlerKind::ThumbDataProcessing
    )
}

pub(super) const fn instruction_runtime_quiet_window_allows_prebatching(quiet_window: GbaMachineLocalQuietWindowProof) -> bool {
    quiet_window.cycle_count() > 1
}

pub(super) fn flush_runtime_safe_active_block_tail_active_cycles(
    machine: &mut GbaMachine,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    batched_active_cycle_count: &mut u32,
) -> Result<(), DolrusError> {
    if *batched_active_cycle_count == 0 {
        return Ok(());
    }

    consume_machine_active_cycles(machine, arm7tdmi_step_summary, *batched_active_cycle_count)?;
    #[cfg(test)]
    {
        machine.arm7tdmi_runtime_safe_active_block_active_cycle_flush_count = machine
            .arm7tdmi_runtime_safe_active_block_active_cycle_flush_count
            .saturating_add(1);
    }
    *batched_active_cycle_count = 0;
    Ok(())
}

pub(super) fn record_low_power_or_idle_machine_cycles(
    step_outcome: &mut GbaMachineArm7tdmiStepSummary,
    machine: &GbaMachine,
    remaining_available_cycles: u32,
) -> Result<(), DolrusError> {
    let active_cycle_count = active_cycle_count_for_low_power_or_idle_machine(machine, remaining_available_cycles);

    record_machine_active_cycles(step_outcome, active_cycle_count)
}

pub(super) fn active_cycle_count_for_low_power_or_idle_machine(
    machine: &GbaMachine,
    remaining_available_cycles: u32,
) -> u32 {
    match machine.arm7tdmi_low_power_state {
        Some(GbaMachineArm7tdmiLowPowerState::Stop) => 0,
        Some(GbaMachineArm7tdmiLowPowerState::Halt) | None => remaining_available_cycles,
    }
}

pub(super) fn consume_cycles_until_irq_entry_deadline_if_due(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    available_cycles: &mut u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    let Some(remaining_irq_entry_delay_cycle_count) = irq_entry_delay_cycles_until_next_runtime_boundary(machine)? else {
        return Ok(());
    };
    if remaining_irq_entry_delay_cycle_count == 0 || remaining_irq_entry_delay_cycle_count > *available_cycles {
        return Ok(());
    }

    consume_machine_active_cycles(machine, arm7tdmi_step_summary, remaining_irq_entry_delay_cycle_count)?;
    let mut irq_entry_deadline_quiet_window = GbaMachineLocalQuietWindowProof::stopped_by_boundary(GbaMachineRuntimeBoundary::new(
        remaining_irq_entry_delay_cycle_count,
        GbaMachineRuntimeBoundaryReason::IrqEntryDeadline,
    ));
    service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        remaining_irq_entry_delay_cycle_count,
        step_collection,
        Some(&mut irq_entry_deadline_quiet_window),
        None,
        Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::IrqEntryDeadline),
    )?;
    *available_cycles -= remaining_irq_entry_delay_cycle_count;
    Ok(())
}

fn service_recorded_exact_runtime_boundary_cycle(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    boundary_reasons: GbaMachineRuntimeBoundaryReasonSet,
    remaining_cycles_after_boundary: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    machine
        .arm7tdmi_performance_counters
        .record_exact_runtime_boundary_cycle();
    let next_chunk = service_exact_runtime_boundary_cycle(
        machine,
        boundary_reasons,
        remaining_cycles_after_boundary,
        step_collection.collect_dma_service_diagnostics(),
    )?;
    if step_collection.collect_runtime_boundary_diagnostics() {
        step_outcome.record_runtime_boundary_exact_cycle();
        record_runtime_boundary_reason_diagnostics(step_outcome, boundary_reasons);
    }
    if next_chunk.is_eventless() {
        runtime_boundary_accumulator.record_serviced_eventless_cycles(next_chunk.active_cycle_count)?;
    } else {
        runtime_boundary_accumulator.record_hardware_boundary_chunk(
            arm7tdmi_step_summary,
            step_outcome,
            next_chunk,
            machine.runtime_scratch.runtime_timer_overflow_cycle_counts(),
            step_collection,
            false,
        )?;
    }

    Ok(())
}

fn service_due_exact_runtime_boundary_cycle(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    boundary_reasons: GbaMachineRuntimeBoundaryReasonSet,
    active_cycle_count: &mut u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    let remaining_cycles_after_boundary = active_cycle_count
        .checked_sub(1)
        .ok_or_else(|| DolrusError::new("gba machine exact runtime boundary service had no active cycle to consume"))?;
    service_recorded_exact_runtime_boundary_cycle(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        boundary_reasons,
        remaining_cycles_after_boundary,
        step_collection,
    )?;
    *active_cycle_count = remaining_cycles_after_boundary;
    Ok(())
}

fn service_eventless_runtime_advance(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    advance_eventless_runtime_cycles(machine, active_cycle_count)?;
    if step_collection.collect_runtime_boundary_diagnostics() {
        step_outcome.record_runtime_boundary_eventless_advance(active_cycle_count);
    }
    runtime_boundary_accumulator.record_serviced_eventless_cycles(active_cycle_count)?;

    Ok(())
}

fn service_failed_prefix_eventless_runtime_advance(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    active_cycle_count: &mut u32,
    eventless_advance_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    record_failed_eventless_runtime_advance_if_collecting(step_outcome, step_collection);
    service_eventless_runtime_advance(
        machine,
        step_outcome,
        runtime_boundary_accumulator,
        eventless_advance_cycle_count,
        step_collection,
    )?;
    *active_cycle_count = active_cycle_count
        .checked_sub(eventless_advance_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine eventless runtime prefix exceeded the remaining active cycle count"))?;
    Ok(())
}

fn service_proven_eventless_runtime_advance(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    proven_quiet_window: &mut GbaMachineLocalQuietWindowProof,
    runtime_advance_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    service_eventless_runtime_advance(
        machine,
        step_outcome,
        runtime_boundary_accumulator,
        runtime_advance_cycle_count,
        step_collection,
    )?;
    proven_quiet_window.consume_runtime_advance(runtime_advance_cycle_count);
    Ok(())
}

fn finish_proven_eventless_runtime_flush(machine: &mut GbaMachine) {
    #[cfg(test)]
    {
        machine.arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count = machine
            .arm7tdmi_runtime_safe_active_block_proven_runtime_flush_count
            .saturating_add(1);
    }
    machine
        .arm7tdmi_performance_counters
        .record_proven_eventless_runtime_flush();
}

fn finish_proven_exact_boundary_runtime_flush(
    machine: &mut GbaMachine,
    proven_quiet_window: &mut GbaMachineLocalQuietWindowProof,
) {
    proven_quiet_window.consume_runtime_advance(1);
    #[cfg(test)]
    {
        machine.arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count = machine
            .arm7tdmi_runtime_safe_active_block_proven_exact_boundary_flush_count
            .saturating_add(1);
    }
    machine
        .arm7tdmi_performance_counters
        .record_proven_exact_boundary_runtime_flush();
}

fn record_runtime_boundary_reason_diagnostics(
    step_outcome: &mut GbaMachineStepOutcome,
    boundary_reasons: GbaMachineRuntimeBoundaryReasonSet,
) {
    for boundary_reason in [
        GbaMachineRuntimeBoundaryReason::PpuPhaseEdge,
        GbaMachineRuntimeBoundaryReason::AudioSample,
        GbaMachineRuntimeBoundaryReason::TimerOverflow,
        GbaMachineRuntimeBoundaryReason::SerialTransfer,
        GbaMachineRuntimeBoundaryReason::IrqEntryDeadline,
        GbaMachineRuntimeBoundaryReason::LowPowerWake,
        GbaMachineRuntimeBoundaryReason::AudioMmioReplayWrite,
    ] {
        if boundary_reasons.contains(boundary_reason) {
            step_outcome.record_runtime_boundary_exact_cycle_reason(boundary_reason.diagnostic_reason());
        }
    }
}

fn record_failed_eventless_runtime_advance_if_collecting(
    step_outcome: &mut GbaMachineStepOutcome,
    step_collection: GbaMachineStepCollection,
) {
    if step_collection.collect_runtime_boundary_diagnostics() {
        step_outcome.record_runtime_boundary_failed_eventless_advance();
    }
}

pub(super) fn service_runtime_step_cycles(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    service_runtime_step_cycles_with_proven_quiet_window(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        active_cycle_count,
        step_collection,
        None,
    )
}

pub(super) fn service_runtime_step_cycles_with_proven_quiet_window(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
    proven_quiet_window: Option<&mut GbaMachineLocalQuietWindowProof>,
) -> Result<(), DolrusError> {
    service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        active_cycle_count,
        step_collection,
        proven_quiet_window,
        None,
        None,
    )
}

pub(super) fn service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    mut active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
    proven_quiet_window: Option<&mut GbaMachineLocalQuietWindowProof>,
    rejected_proof_handler_kind: Option<DecodedHandlerKind>,
    rejected_proof_source: Option<GbaMachineArm7tdmiRejectedProofRuntimeFlushSource>,
) -> Result<(), DolrusError> {
    let mut had_proven_quiet_window = proven_quiet_window.is_some();
    let mut rejected_proof_reason = GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::Unknown;
    if let Some(proven_quiet_window) = proven_quiet_window {
        if active_cycle_count != 0 && *proven_quiet_window == GbaMachineLocalQuietWindowProof::default() {
            *proven_quiet_window = machine_local_runtime_quiet_window(machine, active_cycle_count)?;
        }

        if proven_quiet_window.proves_eventless_runtime_advance(active_cycle_count) {
            if live_eventless_runtime_advance_is_safe(machine, active_cycle_count) {
                service_proven_eventless_runtime_advance(
                    machine,
                    step_outcome,
                    runtime_boundary_accumulator,
                    proven_quiet_window,
                    active_cycle_count,
                    step_collection,
                )?;
                finish_proven_eventless_runtime_flush(machine);
                return Ok(());
            }
            if let Some(live_prefix_cycle_count) = live_eventless_runtime_advance_cycle_count(machine, active_cycle_count)
                && live_prefix_cycle_count != 0
            {
                service_proven_eventless_runtime_advance(
                    machine,
                    step_outcome,
                    runtime_boundary_accumulator,
                    proven_quiet_window,
                    live_prefix_cycle_count,
                    step_collection,
                )?;
                active_cycle_count -= live_prefix_cycle_count;
                *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
                had_proven_quiet_window = false;
            } else {
                rejected_proof_reason = GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::EventlessLiveMismatch;
                record_failed_eventless_runtime_advance_if_collecting(step_outcome, step_collection);
                *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
                return record_rejected_proven_runtime_flush_and_drain_boundaries(
                    machine,
                    step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    active_cycle_count,
                    step_collection,
                    had_proven_quiet_window,
                    rejected_proof_reason,
                    rejected_proof_source,
                    rejected_proof_handler_kind,
                );
            }
        }

        if let Some(boundary_reasons) = proven_quiet_window.eventful_stopping_reasons_at_exact_boundary(active_cycle_count) {
            let eventless_advance_cycle_count = active_cycle_count - 1;
            let eventless_prefix_is_safe = eventless_advance_cycle_count == 0
                || live_eventless_runtime_advance_cycle_count(machine, eventless_advance_cycle_count) == Some(eventless_advance_cycle_count);
            if !eventless_prefix_is_safe {
                rejected_proof_reason = GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::ExactBoundaryPrefixMismatch;
                record_failed_eventless_runtime_advance_if_collecting(step_outcome, step_collection);
                *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
                return record_rejected_proven_runtime_flush_and_drain_boundaries(
                    machine,
                    step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    active_cycle_count,
                    step_collection,
                    had_proven_quiet_window,
                    rejected_proof_reason,
                    rejected_proof_source,
                    rejected_proof_handler_kind,
                );
            } else {
                if eventless_advance_cycle_count != 0 {
                    service_proven_eventless_runtime_advance(
                        machine,
                        step_outcome,
                        runtime_boundary_accumulator,
                        proven_quiet_window,
                        eventless_advance_cycle_count,
                        step_collection,
                    )?;
                }
                service_recorded_exact_runtime_boundary_cycle(
                    machine,
                    step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    boundary_reasons,
                    0,
                    step_collection,
                )?;
                finish_proven_exact_boundary_runtime_flush(machine, proven_quiet_window);
                return Ok(());
            }
        }

        if let Some(boundary_reasons) = proven_quiet_window.eventful_stopping_reasons_within_runtime_advance(active_cycle_count) {
            let boundary_cycle_count = proven_quiet_window.cycle_count();
            let eventless_advance_cycle_count = boundary_cycle_count - 1;
            let eventless_prefix_is_safe = eventless_advance_cycle_count == 0
                || live_eventless_runtime_advance_cycle_count(machine, eventless_advance_cycle_count) == Some(eventless_advance_cycle_count);
            if !eventless_prefix_is_safe {
                rejected_proof_reason = GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::InnerBoundaryPrefixMismatch;
                record_failed_eventless_runtime_advance_if_collecting(step_outcome, step_collection);
                *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
                return record_rejected_proven_runtime_flush_and_drain_boundaries(
                    machine,
                    step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    active_cycle_count,
                    step_collection,
                    had_proven_quiet_window,
                    rejected_proof_reason,
                    rejected_proof_source,
                    rejected_proof_handler_kind,
                );
            } else {
                if eventless_advance_cycle_count != 0 {
                    service_proven_eventless_runtime_advance(
                        machine,
                        step_outcome,
                        runtime_boundary_accumulator,
                        proven_quiet_window,
                        eventless_advance_cycle_count,
                        step_collection,
                    )?;
                }

                let remaining_cycles_after_boundary = active_cycle_count - boundary_cycle_count;
                service_recorded_exact_runtime_boundary_cycle(
                    machine,
                    step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    boundary_reasons,
                    remaining_cycles_after_boundary,
                    step_collection,
                )?;
                finish_proven_exact_boundary_runtime_flush(machine, proven_quiet_window);

                if live_eventless_runtime_advance_is_safe(machine, remaining_cycles_after_boundary) {
                    service_eventless_runtime_advance(
                        machine,
                        step_outcome,
                        runtime_boundary_accumulator,
                        remaining_cycles_after_boundary,
                        step_collection,
                    )?;
                    *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
                    return Ok(());
                }

                *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
                return service_runtime_step_cycles(
                    machine,
                    step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    remaining_cycles_after_boundary,
                    step_collection,
                );
            }
        }

        if rejected_proof_source == Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::InstructionRuntime)
            && proven_quiet_window.stops_at_only_irq_entry_deadline()
            && proven_quiet_window.cycle_count() < active_cycle_count
        {
            if live_eventless_runtime_advance_is_safe(machine, active_cycle_count) {
                service_proven_eventless_runtime_advance(
                    machine,
                    step_outcome,
                    runtime_boundary_accumulator,
                    proven_quiet_window,
                    active_cycle_count,
                    step_collection,
                )?;
                finish_proven_eventless_runtime_flush(machine);
                return Ok(());
            }
            rejected_proof_reason = GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::EventlessLiveMismatch;
        }

        if proven_quiet_window.stopping_reasons.is_none() && proven_quiet_window.cycle_count != 0 && proven_quiet_window.cycle_count < active_cycle_count {
            if let Some(proven_prefix_cycle_count) = live_eventless_runtime_advance_cycle_count(machine, proven_quiet_window.cycle_count)
                && proven_prefix_cycle_count != 0
            {
                service_proven_eventless_runtime_advance(
                    machine,
                    step_outcome,
                    runtime_boundary_accumulator,
                    proven_quiet_window,
                    proven_prefix_cycle_count,
                    step_collection,
                )?;
                active_cycle_count -= proven_prefix_cycle_count;
                *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
                had_proven_quiet_window = false;
            } else {
                rejected_proof_reason = GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::EventlessLiveMismatch;
            }
        }

        if rejected_proof_reason == GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::Unknown {
            rejected_proof_reason = match proven_quiet_window.stopping_reasons {
                Some(stopping_reasons) if stopping_reasons.contains_scheduler_only_runtime_boundary() => {
                    GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::NonCarriableSchedulerBoundary
                }
                _ => GbaMachineArm7tdmiRejectedProofRuntimeFlushReason::ProofDoesNotCoverSpan,
            };
        }
        *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
    }

    record_generic_runtime_flush_performance(
        machine,
        had_proven_quiet_window,
        rejected_proof_reason,
        rejected_proof_source,
        rejected_proof_handler_kind,
    );
    service_generic_runtime_step_cycles(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        active_cycle_count,
        step_collection,
    )
}

fn service_generic_runtime_step_cycles(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    mut active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    if service_generic_runtime_prefix(machine, step_outcome, runtime_boundary_accumulator, &mut active_cycle_count, step_collection)? {
        return Ok(());
    }

    drain_generic_runtime_boundaries(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        active_cycle_count,
        step_collection,
    )
}

fn record_rejected_proven_runtime_flush_and_drain_boundaries(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
    had_proven_quiet_window: bool,
    rejected_proof_reason: GbaMachineArm7tdmiRejectedProofRuntimeFlushReason,
    rejected_proof_source: Option<GbaMachineArm7tdmiRejectedProofRuntimeFlushSource>,
    rejected_proof_handler_kind: Option<DecodedHandlerKind>,
) -> Result<(), DolrusError> {
    record_generic_runtime_flush_performance(
        machine,
        had_proven_quiet_window,
        rejected_proof_reason,
        rejected_proof_source,
        rejected_proof_handler_kind,
    );
    drain_generic_runtime_boundaries(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        active_cycle_count,
        step_collection,
    )
}

fn service_generic_runtime_prefix(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    active_cycle_count: &mut u32,
    step_collection: GbaMachineStepCollection,
) -> Result<bool, DolrusError> {
    let quiet_window = machine_local_runtime_quiet_window(machine, *active_cycle_count)?;
    if quiet_window.reaches_request_cap(*active_cycle_count) && live_eventless_runtime_advance_is_safe(machine, *active_cycle_count) {
        service_eventless_runtime_advance(machine, step_outcome, runtime_boundary_accumulator, *active_cycle_count, step_collection)?;
        return Ok(true);
    }

    if let Some(eventless_advance_cycle_count) = quiet_window.eventless_prefix_before_eventful_boundary() {
        if let Some(eventless_advance_cycle_count) = live_eventless_runtime_advance_cycle_count(machine, eventless_advance_cycle_count) {
            if eventless_advance_cycle_count == 0 {
                record_failed_eventless_runtime_advance_if_collecting(step_outcome, step_collection);
            } else {
                service_failed_prefix_eventless_runtime_advance(
                    machine,
                    step_outcome,
                    runtime_boundary_accumulator,
                    active_cycle_count,
                    eventless_advance_cycle_count,
                    step_collection,
                )?;
            }
        } else {
            record_failed_eventless_runtime_advance_if_collecting(step_outcome, step_collection);
        }
    } else if let Some(eventless_advance_cycle_count) = resolve_eventless_runtime_advance_cycle_count(machine, *active_cycle_count)? {
        if eventless_advance_cycle_count == *active_cycle_count {
            service_eventless_runtime_advance(machine, step_outcome, runtime_boundary_accumulator, *active_cycle_count, step_collection)?;
            return Ok(true);
        }

        if eventless_advance_cycle_count != 0 {
            service_failed_prefix_eventless_runtime_advance(
                machine,
                step_outcome,
                runtime_boundary_accumulator,
                active_cycle_count,
                eventless_advance_cycle_count,
                step_collection,
            )?;
        } else {
            record_failed_eventless_runtime_advance_if_collecting(step_outcome, step_collection);
        }
    } else {
        record_failed_eventless_runtime_advance_if_collecting(step_outcome, step_collection);
    }

    Ok(false)
}

fn drain_generic_runtime_boundaries(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    mut active_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    while active_cycle_count != 0 {
        exact_eventless_runtime_boundary_is_due(machine)?;

        let Some(next_boundary) = next_eventless_runtime_boundary(machine)? else {
            let next_chunk = step_runtime_hardware_chunk(machine, active_cycle_count)?;
            if next_chunk.is_eventless() {
                if step_collection.collect_runtime_boundary_diagnostics() {
                    step_outcome.record_runtime_boundary_eventless_advance(next_chunk.active_cycle_count);
                }
                return runtime_boundary_accumulator.record_serviced_eventless_cycles(next_chunk.active_cycle_count);
            }

            return runtime_boundary_accumulator.record_hardware_boundary_chunk(
                arm7tdmi_step_summary,
                step_outcome,
                next_chunk,
                machine.runtime_scratch.runtime_timer_overflow_cycle_counts(),
                step_collection,
                true,
            );
        };
        if next_boundary.cycle_count <= 1 {
            service_due_exact_runtime_boundary_cycle(
                machine,
                step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                next_boundary.reasons,
                &mut active_cycle_count,
                step_collection,
            )?;
            continue;
        }

        let Some(eventless_advance_cycle_count) = live_eventless_runtime_advance_cycle_count(machine, active_cycle_count.min(next_boundary.cycle_count - 1))
        else {
            service_due_exact_runtime_boundary_cycle(
                machine,
                step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                next_boundary.reasons,
                &mut active_cycle_count,
                step_collection,
            )?;
            continue;
        };
        service_eventless_runtime_advance(
            machine,
            step_outcome,
            runtime_boundary_accumulator,
            eventless_advance_cycle_count,
            step_collection,
        )?;
        active_cycle_count -= eventless_advance_cycle_count;

        if active_cycle_count == 0 {
            break;
        }

        service_due_exact_runtime_boundary_cycle(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            next_boundary.reasons,
            &mut active_cycle_count,
            step_collection,
        )?;
    }

    Ok(())
}

pub(super) fn service_instruction_runtime_boundaries(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    instruction_step: &GbaMachineArm7tdmiInstructionStep,
    decoded_handler_kind: Option<DecodedHandlerKind>,
    thumb_load_store_runtime_flush_diagnostic: Option<GbaMachineArm7tdmiThumbLoadStoreRuntimeFlushDiagnostic>,
    active_cycle_count: u32,
    post_instruction_dma_service_summary: Option<GbaMachineDmaServiceSummary>,
    step_collection: GbaMachineStepCollection,
    proven_quiet_window: Option<&mut GbaMachineLocalQuietWindowProof>,
) -> Result<(), DolrusError> {
    if active_cycle_count == 0 {
        return Ok(());
    }
    let Some(audio_mmio_replay_plan) = instruction_step.audio_mmio_replay_plan() else {
        if post_instruction_dma_service_summary.is_some_and(|post_instruction_dma_service_summary| !post_instruction_dma_service_summary.matches_idle_summary())
        {
            let had_proven_quiet_window = proven_quiet_window.is_some();
            if let Some(proven_quiet_window) = proven_quiet_window {
                *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
            }
            machine
                .arm7tdmi_performance_counters
                .record_generic_runtime_flush_after_post_instruction_dma(had_proven_quiet_window);
            if had_proven_quiet_window {
                record_generic_runtime_flush_after_post_instruction_dma_diagnostics(machine, thumb_load_store_runtime_flush_diagnostic);
            } else {
                record_generic_runtime_flush_without_proof_diagnostics(
                    machine,
                    decoded_handler_kind,
                    instruction_step.instruction_address(),
                    thumb_load_store_runtime_flush_diagnostic,
                );
            }
            return service_runtime_step_cycles(
                machine,
                step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                active_cycle_count,
                step_collection,
            );
        }
        if proven_quiet_window.is_none() {
            record_generic_runtime_flush_without_proof_diagnostics(
                machine,
                decoded_handler_kind,
                instruction_step.instruction_address(),
                thumb_load_store_runtime_flush_diagnostic,
            );
        }
        return service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            active_cycle_count,
            step_collection,
            proven_quiet_window,
            decoded_handler_kind,
            Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::InstructionRuntime),
        );
    };
    if post_instruction_dma_service_summary
        .is_some_and(|post_instruction_dma_service_summary| !post_instruction_dma_service_summary.audio_mmio_timed_replay_safe())
        || !audio_mmio_replay_plan.replay_is_safe()
    {
        if let Some(proven_quiet_window) = proven_quiet_window {
            *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
        }
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_audio_replay_unsafe();
        record_generic_runtime_flush_without_proof_diagnostics(
            machine,
            decoded_handler_kind,
            instruction_step.instruction_address(),
            thumb_load_store_runtime_flush_diagnostic,
        );
        return service_runtime_step_cycles(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            active_cycle_count,
            step_collection,
        );
    }
    if let Some(proven_quiet_window) = proven_quiet_window {
        *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
    }

    replay_instruction_audio_mmio_timed_step(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        audio_mmio_replay_plan,
        active_cycle_count,
        step_collection,
    )?;
    if active_cycle_count == instruction_step.cycle_count() {
        return Ok(());
    }
    if machine.arm7tdmi_audio_mmio_replay_overrun.is_some() {
        return Err(DolrusError::new(
            "gba machine attempted to stage a second audio MMIO replay overrun before the prior replay overrun was consumed",
        ));
    }

    machine.arm7tdmi_audio_mmio_replay_overrun = Some(GbaMachinePendingInstructionAudioMmioReplay::new(
        audio_mmio_replay_plan.clone(),
        instruction_step.cycle_count(),
        active_cycle_count,
    )?);
    machine.invalidate_runtime_audio_mmio_replay_deadline();
    Ok(())
}

pub(super) fn service_prepared_run_audio_mmio_replay_runtime_boundaries(
    machine: &mut GbaMachine,
    step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    audio_mmio_replay_step: &GbaMachineArm7tdmiRunAudioMmioReplayStep,
    active_cycle_count: u32,
    post_instruction_dma_service_summary: Option<GbaMachineDmaServiceSummary>,
    step_collection: GbaMachineStepCollection,
    mut proven_quiet_window: Option<&mut GbaMachineLocalQuietWindowProof>,
) -> Result<(), DolrusError> {
    if active_cycle_count == 0 {
        return Ok(());
    }
    let replay_instruction_end_cycle_count = audio_mmio_replay_step
        .preceding_cycle_count()
        .checked_add(audio_mmio_replay_step.instruction_cycle_count())
        .ok_or_else(|| DolrusError::new("gba machine prepared audio MMIO replay cycle count overflowed"))?;
    if replay_instruction_end_cycle_count > active_cycle_count {
        return Err(DolrusError::new(
            "gba machine prepared audio MMIO replay exceeded the prepared run runtime boundary",
        ));
    }
    let trailing_cycle_count = active_cycle_count - replay_instruction_end_cycle_count;

    if post_instruction_dma_service_summary
        .is_some_and(|post_instruction_dma_service_summary| !post_instruction_dma_service_summary.audio_mmio_timed_replay_safe())
        || !audio_mmio_replay_step.replay_plan().replay_is_safe()
    {
        if let Some(proven_quiet_window) = proven_quiet_window {
            *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
        }
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_audio_replay_unsafe();
        return service_runtime_step_cycles(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            active_cycle_count,
            step_collection,
        );
    }

    let preceding_cycle_count = audio_mmio_replay_step.preceding_cycle_count();
    if preceding_cycle_count != 0 {
        service_runtime_step_cycles_with_proven_quiet_window_and_rejected_handler(
            machine,
            step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            preceding_cycle_count,
            step_collection,
            proven_quiet_window.as_deref_mut(),
            None,
            Some(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::BatchedInstructionRuntime),
        )?;
    }
    if let Some(proven_quiet_window) = proven_quiet_window {
        *proven_quiet_window = GbaMachineLocalQuietWindowProof::default();
    }

    replay_instruction_audio_mmio_timed_step(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        audio_mmio_replay_step.replay_plan(),
        audio_mmio_replay_step.instruction_cycle_count(),
        step_collection,
    )?;
    service_runtime_step_cycles(
        machine,
        step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        trailing_cycle_count,
        step_collection,
    )
}

fn record_generic_runtime_flush_without_proof_handler(
    machine: &mut GbaMachine,
    decoded_handler_kind: Option<DecodedHandlerKind>,
) {
    if let Some(decoded_handler_kind) = decoded_handler_kind {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_without_proof_handler(performance_handler_kind(decoded_handler_kind));
    }
}

fn record_generic_runtime_flush_without_proof_diagnostics(
    machine: &mut GbaMachine,
    decoded_handler_kind: Option<DecodedHandlerKind>,
    instruction_address: u32,
    thumb_load_store_runtime_flush_diagnostic: Option<GbaMachineArm7tdmiThumbLoadStoreRuntimeFlushDiagnostic>,
) {
    record_generic_runtime_flush_without_proof_handler(machine, decoded_handler_kind);
    if decoded_handler_kind == Some(DecodedHandlerKind::ThumbBlockDataTransfer) {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_without_proof_thumb_block_data_transfer_pc(instruction_address);
    }
    if let Some(thumb_load_store_runtime_flush_diagnostic) = thumb_load_store_runtime_flush_diagnostic {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_without_proof_thumb_load_store_shape_diagnostic(
                thumb_load_store_runtime_flush_diagnostic.raw_opcode_bits,
                thumb_load_store_runtime_flush_diagnostic.address,
                thumb_load_store_runtime_flush_diagnostic.access_width,
                thumb_load_store_runtime_flush_diagnostic.stored_value,
                thumb_load_store_runtime_flush_diagnostic.dma_pending,
            );
    }
}

fn record_generic_runtime_flush_after_post_instruction_dma_diagnostics(
    machine: &mut GbaMachine,
    thumb_load_store_runtime_flush_diagnostic: Option<GbaMachineArm7tdmiThumbLoadStoreRuntimeFlushDiagnostic>,
) {
    if let Some(thumb_load_store_runtime_flush_diagnostic) = thumb_load_store_runtime_flush_diagnostic {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_post_instruction_dma_thumb_load_store_diagnostic(
                thumb_load_store_runtime_flush_diagnostic.address,
                thumb_load_store_runtime_flush_diagnostic.access_width,
                thumb_load_store_runtime_flush_diagnostic.stored_value,
                thumb_load_store_runtime_flush_diagnostic.dma_pending,
            );
    }
}

fn record_generic_runtime_flush_performance(
    machine: &mut GbaMachine,
    had_proven_quiet_window: bool,
    rejected_proof_reason: GbaMachineArm7tdmiRejectedProofRuntimeFlushReason,
    rejected_proof_source: Option<GbaMachineArm7tdmiRejectedProofRuntimeFlushSource>,
    rejected_proof_handler_kind: Option<DecodedHandlerKind>,
) {
    machine
        .arm7tdmi_performance_counters
        .record_generic_runtime_flush();
    if had_proven_quiet_window {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_rejected_proof();
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_rejected_proof_reason(rejected_proof_reason);
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_rejected_proof_source(
                rejected_proof_source.unwrap_or(GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::Unknown),
            );
        record_generic_runtime_flush_after_rejected_proof_handler(machine, rejected_proof_handler_kind);
    } else {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_without_proof();
    }
}

fn record_generic_runtime_flush_after_rejected_proof_handler(
    machine: &mut GbaMachine,
    decoded_handler_kind: Option<DecodedHandlerKind>,
) {
    if let Some(decoded_handler_kind) = decoded_handler_kind {
        machine
            .arm7tdmi_performance_counters
            .record_generic_runtime_flush_after_rejected_proof_handler(performance_handler_kind(decoded_handler_kind));
    }
}

#[cfg(test)]
pub(super) fn instruction_audio_mmio_replay_is_allowed(
    instruction_step: &GbaMachineArm7tdmiInstructionStep,
    post_instruction_dma_service_summary: GbaMachineDmaServiceSummary,
) -> bool {
    post_instruction_dma_service_summary.audio_mmio_timed_replay_safe()
        && instruction_step
            .audio_mmio_replay_plan()
            .is_some_and(GbaMachineInstructionAudioMmioReplayPlan::replay_is_safe)
}
