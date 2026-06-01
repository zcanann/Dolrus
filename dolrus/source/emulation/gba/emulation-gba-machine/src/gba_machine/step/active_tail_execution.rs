use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiPreparedEffectBlockEntryClass;
use common_types::ArenaHandle;
use emulation_common_effect_graph_representations::EffectGraphBulkMemoryPlan;

use super::super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::super::arm7tdmi_bulk_memory_plan_execution::GbaMachineArm7tdmiBulkMemoryPlanExecutionResult;
use super::super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardResult;
use super::super::arm7tdmi_effect_block::GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns;
use super::super::arm7tdmi_executable_span::{GbaMachineArm7tdmiActiveTailExecutableSpanCandidate, GbaMachineArm7tdmiPreRegisterDirectSafeObservation};
use super::prepared_static_direct_memory_execution_block::prepared_static_direct_memory_poll_tail_source_for_execution_address;
use super::*;

enum GbaMachineArm7tdmiActiveTailEffectRunDispatch {
    Run {
        step: Option<GbaMachineArm7tdmiActiveBlockTailRunStep>,
        direct_memory_plan_was_active: bool,
        prepared_instruction_source_after_run: Option<GbaMachineArm7tdmiInstructionExecutionSource>,
    },
    DirectMemoryPlanBudgetExhausted,
    DirectMemoryPlanStoppedBeforeRun,
}

const ACTIVE_TAIL_PREPARED_STATIC_FORWARD_LOOKUP_OP_COUNT: u16 = 8;

type GbaMachineArm7tdmiPreparedStaticLookupMissKey = (u32, ArmExecutionMode, ArenaHandle);

fn prepared_static_lookup_miss_key_for_active_tail_cursor(
    active_block_tail_cursor: &GbaMachineArm7tdmiActiveBlockTailCursor
) -> GbaMachineArm7tdmiPreparedStaticLookupMissKey {
    (
        active_block_tail_cursor.instruction_address(),
        active_block_tail_cursor.execution_mode(),
        active_block_tail_cursor.execution_block_handle(),
    )
}

pub(super) fn execute_runtime_safe_active_block_tail_loop(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    available_cycles: &mut u32,
    mut instruction_runtime_window: GbaMachineInstructionRuntimeWindow<'_>,
    step_collection: GbaMachineStepCollection,
    mut active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    mut remaining_op_count: u16,
    prepared_effect_block_entry: bool,
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    let mut batched_active_cycle_count = 0u32;
    let has_static_prepared_entries = machine.has_static_arm7tdmi_prepared_entries();

    let initial_effect_block_runs = machine.executable_effect_block_runs_for_active_tail_cursor(active_block_tail_cursor);
    let mut pending_effect_block_runs = Some(initial_effect_block_runs);
    let mut register_only_run_setup_is_trusted = initial_effect_block_runs.register_tape().is_some();
    if initial_effect_block_runs.runtime_safe_op_count() != 0 {
        remaining_op_count = remaining_op_count.min(initial_effect_block_runs.runtime_safe_op_count());
    }
    let mut pending_prepared_instruction_source = None;
    let mut prepared_static_lookup_miss_key = None;
    let mut active_executable_span_candidate = GbaMachineArm7tdmiActiveTailExecutableSpanCandidate::default();
    loop {
        if has_static_prepared_entries {
            let active_tail_cursor_lookup_miss_key = prepared_static_lookup_miss_key_for_active_tail_cursor(&active_block_tail_cursor);
            let active_tail_cursor_lookup_is_known_miss =
                pending_prepared_instruction_source.is_none() && prepared_static_lookup_miss_key == Some(active_tail_cursor_lookup_miss_key);
            if active_tail_cursor_lookup_is_known_miss {
                prepared_static_lookup_miss_key = None;
            } else if let Some(prepared_instruction_source) = prepared_static_instruction_execution_source_for_active_tail_cursor_or_pending(
                machine,
                &active_block_tail_cursor,
                &mut pending_prepared_instruction_source,
            ) {
                flush_active_tail_cycles_and_runtime_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut batched_active_cycle_count,
                    &mut instruction_runtime_window,
                    step_collection,
                )?;
                cache_prepared_static_instruction_execution_source(machine, prepared_instruction_source);
                return Ok(Some(prepared_instruction_source));
            } else {
                prepared_static_lookup_miss_key = Some(active_tail_cursor_lookup_miss_key);
            }
        }

        let effect_block_runs = match pending_effect_block_runs.take() {
            Some(effect_block_runs) => effect_block_runs,
            None => machine.executable_effect_block_runs_for_active_tail_cursor(active_block_tail_cursor),
        };
        let runtime_safe_run_cycle_budget = instruction_runtime_window.cycle_budget(*available_cycles);
        machine
            .arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_preproved_runtime_safe_cursor_hit(effect_block_runs.runtime_safe_op_count());
        let effect_run_dispatch = if let Some(prepared_bulk_effect_run_dispatch) = try_execute_active_tail_prepared_bulk_memory_plan_run(
            machine,
            active_block_tail_cursor,
            effect_block_runs.bulk_memory_plan(),
            runtime_safe_run_cycle_budget,
        )? {
            prepared_bulk_effect_run_dispatch
        } else {
            execute_active_tail_observed_effect_block_run(
                machine,
                &mut active_executable_span_candidate,
                active_block_tail_cursor,
                effect_block_runs,
                runtime_safe_run_cycle_budget,
                remaining_op_count,
                has_static_prepared_entries,
                &mut register_only_run_setup_is_trusted,
            )?
        };
        let (runtime_safe_tail_run_step, direct_safe_executable_span_is_active) = match effect_run_dispatch {
            GbaMachineArm7tdmiActiveTailEffectRunDispatch::Run {
                step,
                direct_memory_plan_was_active,
                prepared_instruction_source_after_run,
            } => {
                pending_prepared_instruction_source = prepared_instruction_source_after_run;
                (step, direct_memory_plan_was_active)
            }
            GbaMachineArm7tdmiActiveTailEffectRunDispatch::DirectMemoryPlanBudgetExhausted => {
                flush_active_tail_cycles_and_runtime_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut batched_active_cycle_count,
                    &mut instruction_runtime_window,
                    step_collection,
                )?;
                return Ok(None);
            }
            GbaMachineArm7tdmiActiveTailEffectRunDispatch::DirectMemoryPlanStoppedBeforeRun => {
                return trusted_active_block_tail_source_after_flushing_active_cycles(
                    machine,
                    arm7tdmi_step_summary,
                    &mut batched_active_cycle_count,
                    active_block_tail_cursor,
                );
            }
        };
        if let Some(runtime_safe_tail_run_step) = runtime_safe_tail_run_step {
            let run_executed_instruction_count = runtime_safe_tail_run_step.executed_instruction_count();
            if step_collection.collect_step_outcome_effect_graph_refinement_samples() {
                machine_step_outcome.record_effect_graph_refinement_sequential_samples(
                    active_block_tail_cursor.instruction_address(),
                    active_block_tail_cursor.execution_mode(),
                    run_executed_instruction_count,
                );
            }
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_preproved_runtime_safe_run(
                    run_executed_instruction_count.min(u32::from(effect_block_runs.runtime_safe_op_count())),
                );
            if prepared_effect_block_entry {
                machine
                    .arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution_with_class(
                        run_executed_instruction_count,
                        GbaMachineArm7tdmiPreparedEffectBlockEntryClass::ActiveTail,
                    );
            }
            if !direct_safe_executable_span_is_active {
                active_executable_span_candidate.clear();
            }
            let run_cycle_count = runtime_safe_tail_run_step.cycle_count();
            if run_cycle_count == 0 {
                return Err(DolrusError::new("gba machine ARM7TDMI timing recorded a zero-cycle runtime-safe tail run"));
            }
            #[cfg(test)]
            {
                machine.arm7tdmi_runtime_safe_active_block_loop_instruction_count = machine
                    .arm7tdmi_runtime_safe_active_block_loop_instruction_count
                    .saturating_add(run_executed_instruction_count);
            }
            let run_requires_runtime_flush_after_read = runtime_safe_tail_run_step.requires_runtime_flush_after_read();
            let run_requires_post_instruction_dma_service = runtime_safe_tail_run_step.requires_post_instruction_dma_service();
            let mut run_next_tail_cursor = runtime_safe_tail_run_step.into_next_tail_cursor();
            if pending_prepared_instruction_source.is_none() && has_static_prepared_entries && direct_safe_executable_span_is_active {
                pending_prepared_instruction_source =
                    prepared_static_direct_memory_poll_tail_source_after_direct_safe_active_tail_run(machine, run_next_tail_cursor.as_ref());
            }
            pending_prepared_instruction_source =
                prepared_static_instruction_execution_source_after_active_tail_run(pending_prepared_instruction_source, run_next_tail_cursor.as_ref());
            arm7tdmi_step_summary.executed_instruction_count = arm7tdmi_step_summary
                .executed_instruction_count
                .checked_add(run_executed_instruction_count)
                .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI instruction count overflowed during runtime-safe tail run"))?;
            let post_instruction_dma_service_summary = if !run_requires_post_instruction_dma_service || machine.dma_controller.pending_channel().is_none() {
                None
            } else {
                Some(
                    machine
                        .service_all_pending_dma_transfers_with_audio_mmio_replay_summary_and_diagnostics(step_collection.collect_dma_service_diagnostics())?,
                )
            };
            arm7tdmi_step_summary.serviced_dma_transfer_count = arm7tdmi_step_summary
                .serviced_dma_transfer_count
                .checked_add(post_instruction_dma_service_summary.map_or(0, GbaMachineDmaServiceSummary::serviced_transfer_count))
                .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI step serviced DMA transfer count overflowed after runtime-safe tail run"))?;
            if step_collection.collect_dma_service_diagnostics()
                && let Some(post_instruction_dma_service_summary) = post_instruction_dma_service_summary
            {
                record_dma_service_summary_diagnostics(arm7tdmi_step_summary, post_instruction_dma_service_summary);
            }
            if post_instruction_dma_service_summary
                .is_some_and(|post_instruction_dma_service_summary| !post_instruction_dma_service_summary.matches_idle_summary())
            {
                active_executable_span_candidate.clear();
                run_next_tail_cursor = None;
                pending_prepared_instruction_source = None;
            }

            let consumed_run_cycle_count = run_cycle_count.min(*available_cycles);
            batched_active_cycle_count = batched_active_cycle_count
                .checked_add(consumed_run_cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine runtime-safe tail active cycle count overflowed"))?;
            let run_fits_batch = run_cycle_count <= *available_cycles && instruction_runtime_window.can_batch_cycles(run_cycle_count)?;
            let run_can_stay_batched = run_fits_batch
                && !run_requires_runtime_flush_after_read
                && post_instruction_dma_service_summary.is_none_or(GbaMachineDmaServiceSummary::matches_idle_summary);
            if run_can_stay_batched {
                instruction_runtime_window.record_batched_cycles(run_cycle_count, "gba machine batched runtime-safe tail run cycle count overflowed")?;
            } else {
                service_rejected_runtime_safe_tail_run_cycles(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut batched_active_cycle_count,
                    &mut instruction_runtime_window,
                    consumed_run_cycle_count,
                    step_collection,
                    !run_requires_runtime_flush_after_read,
                )?;
            }

            if run_cycle_count > *available_cycles {
                machine.arm7tdmi_cycle_overrun = run_cycle_count - *available_cycles;
                *available_cycles = 0;
                flush_active_tail_cycles_and_runtime_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut batched_active_cycle_count,
                    &mut instruction_runtime_window,
                    step_collection,
                )?;
                return Ok(None);
            }

            *available_cycles -= run_cycle_count;
            let executed_run_op_count = u16::try_from(run_executed_instruction_count)
                .map_err(|_| DolrusError::new("gba machine runtime-safe tail run instruction count exceeded tail op range"))?;
            remaining_op_count = remaining_op_count.saturating_sub(executed_run_op_count);
            if !run_can_stay_batched {
                return next_active_block_tail_execution_source_from_carried_cursor_or_pending(
                    machine,
                    run_next_tail_cursor,
                    pending_prepared_instruction_source.take(),
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut instruction_runtime_window,
                    step_collection,
                );
            }
            if instruction_runtime_window.is_exactly_full() {
                let can_reopen_runtime_window_after_boundary = instruction_runtime_window.exactly_full_boundary_allows_active_tail_continuation();
                flush_active_tail_cycles_and_runtime_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut batched_active_cycle_count,
                    &mut instruction_runtime_window,
                    step_collection,
                )?;
                if *available_cycles == 0 {
                    return Ok(None);
                }
                if let Some(next_cursor) = run_next_tail_cursor {
                    let next_remaining_op_count = if remaining_op_count == 0 {
                        next_cursor.remaining_runtime_safe_op_count()
                    } else {
                        remaining_op_count
                    };
                    if next_remaining_op_count != 0
                        && can_reopen_runtime_window_after_boundary
                        && try_reopen_runtime_safe_tail_window_after_boundary(machine, &mut instruction_runtime_window, *available_cycles)?
                    {
                        if remaining_op_count == 0 {
                            if direct_safe_executable_span_is_active {
                                machine
                                    .arm7tdmi_performance_counters
                                    .record_runtime_safe_active_block_tail_direct_safe_instruction_stitch();
                            } else {
                                machine
                                    .arm7tdmi_performance_counters
                                    .record_runtime_safe_active_block_tail_register_run_stitch();
                            }
                        }
                        active_block_tail_cursor = next_cursor;
                        remaining_op_count = next_remaining_op_count;
                        register_only_run_setup_is_trusted = !direct_safe_executable_span_is_active;
                        continue;
                    }
                }
                return next_active_block_tail_execution_source_from_carried_cursor_or_pending(
                    machine,
                    run_next_tail_cursor,
                    pending_prepared_instruction_source.take(),
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut instruction_runtime_window,
                    step_collection,
                );
            }

            if *available_cycles == 0 {
                flush_active_tail_cycles_and_runtime_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut batched_active_cycle_count,
                    &mut instruction_runtime_window,
                    step_collection,
                )?;
                return Ok(None);
            }

            let Some(next_cursor) = run_next_tail_cursor else {
                flush_active_tail_cycles_and_runtime_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut batched_active_cycle_count,
                    &mut instruction_runtime_window,
                    step_collection,
                )?;
                return Ok(None);
            };
            if remaining_op_count == 0 {
                let next_remaining_op_count = next_cursor.remaining_runtime_safe_op_count();
                if next_remaining_op_count != 0 {
                    if direct_safe_executable_span_is_active {
                        machine
                            .arm7tdmi_performance_counters
                            .record_runtime_safe_active_block_tail_direct_safe_instruction_stitch();
                    } else {
                        machine
                            .arm7tdmi_performance_counters
                            .record_runtime_safe_active_block_tail_register_run_stitch();
                    }
                    active_block_tail_cursor = next_cursor;
                    remaining_op_count = next_remaining_op_count;
                    register_only_run_setup_is_trusted = !direct_safe_executable_span_is_active;
                    continue;
                }
                return next_active_block_tail_execution_source_after_flushing_active_cycles(
                    machine,
                    Some(next_cursor),
                    pending_prepared_instruction_source.take(),
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut batched_active_cycle_count,
                    &mut instruction_runtime_window,
                    step_collection,
                );
            }

            active_block_tail_cursor = next_cursor;
            register_only_run_setup_is_trusted = true;
            continue;
        }

        let runtime_safe_tail_step_used_direct_safe_memory_plan = active_block_tail_cursor.memory_plan_kind() != GbaMachineArm7tdmiBlockMemoryPlanKind::None;
        let runtime_safe_tail_step = if runtime_safe_tail_step_used_direct_safe_memory_plan {
            active_executable_span_candidate.observe_direct_safe_cursor(machine, active_block_tail_cursor)?;
            if active_executable_span_candidate.should_skip_register_only_probe()
                && !active_executable_span_candidate.current_plan_needs_instruction_boundary_step()
            {
                continue;
            }
            match active_executable_span_candidate.execute_direct_safe_cursor_step(machine, active_block_tail_cursor)? {
                Some(direct_safe_step) => Some(direct_safe_step),
                None => {
                    return trusted_active_block_tail_source_after_flushing_active_cycles(
                        machine,
                        arm7tdmi_step_summary,
                        &mut batched_active_cycle_count,
                        active_block_tail_cursor,
                    );
                }
            }
        } else {
            active_executable_span_candidate.clear();
            execute_next_runtime_safe_active_block_tail_instruction(machine, active_block_tail_cursor)?
        };

        let Some(runtime_safe_tail_step) = runtime_safe_tail_step else {
            machine
                .arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            flush_active_tail_cycles_and_runtime_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                &mut batched_active_cycle_count,
                &mut instruction_runtime_window,
                step_collection,
            )?;
            return Ok(None);
        };
        machine
            .arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_preproved_runtime_safe_run(u32::from(effect_block_runs.runtime_safe_op_count().min(1)));
        let instruction_requires_runtime_flush_after_read = runtime_safe_tail_step.requires_runtime_flush_after_read();
        let (instruction_step, mut next_tail_cursor) = runtime_safe_tail_step.into_parts();
        #[cfg(test)]
        {
            machine.arm7tdmi_runtime_safe_active_block_loop_instruction_count = machine
                .arm7tdmi_runtime_safe_active_block_loop_instruction_count
                .saturating_add(1);
        }

        if instruction_step.cycle_count() == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle runtime-safe tail instruction",
            ));
        }
        arm7tdmi_step_summary.executed_instruction_count = arm7tdmi_step_summary
            .executed_instruction_count
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI instruction count overflowed during runtime-safe tail looping"))?;
        let post_instruction_dma_service_summary = if machine.dma_controller.pending_channel().is_none() {
            None
        } else {
            Some(machine.service_all_pending_dma_transfers_with_audio_mmio_replay_summary_and_diagnostics(step_collection.collect_dma_service_diagnostics())?)
        };
        arm7tdmi_step_summary.serviced_dma_transfer_count = arm7tdmi_step_summary
            .serviced_dma_transfer_count
            .checked_add(post_instruction_dma_service_summary.map_or(0, GbaMachineDmaServiceSummary::serviced_transfer_count))
            .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI step serviced DMA transfer count overflowed after runtime-safe tail instruction"))?;
        if step_collection.collect_dma_service_diagnostics()
            && let Some(post_instruction_dma_service_summary) = post_instruction_dma_service_summary
        {
            record_dma_service_summary_diagnostics(arm7tdmi_step_summary, post_instruction_dma_service_summary);
        }
        if post_instruction_dma_service_summary.is_some_and(|post_instruction_dma_service_summary| !post_instruction_dma_service_summary.matches_idle_summary())
        {
            active_executable_span_candidate.clear();
            next_tail_cursor = None;
        }
        if pending_prepared_instruction_source.is_none() && has_static_prepared_entries && runtime_safe_tail_step_used_direct_safe_memory_plan {
            pending_prepared_instruction_source =
                prepared_static_direct_memory_poll_tail_source_after_direct_safe_active_tail_run(machine, next_tail_cursor.as_ref());
        }

        let consumed_instruction_cycle_count = instruction_step.cycle_count().min(*available_cycles);
        batched_active_cycle_count = batched_active_cycle_count
            .checked_add(consumed_instruction_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine runtime-safe tail active cycle count overflowed"))?;
        let instruction_has_audio_mmio_replay = instruction_step.audio_mmio_replay_plan().is_some();
        let instruction_can_stay_batched = !instruction_requires_runtime_flush_after_read
            && !instruction_has_audio_mmio_replay
            && instruction_runtime_window.can_batch_cycles(instruction_step.cycle_count())?
            && instruction_step.cycle_count() <= *available_cycles
            && post_instruction_dma_service_summary.is_none_or(GbaMachineDmaServiceSummary::matches_idle_summary);
        if instruction_can_stay_batched {
            instruction_runtime_window.record_batched_cycles(instruction_step.cycle_count(), "gba machine batched runtime-safe tail cycle count overflowed")?;
        } else {
            service_rejected_runtime_safe_tail_instruction_boundaries(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                &mut batched_active_cycle_count,
                &mut instruction_runtime_window,
                &instruction_step,
                active_block_tail_cursor.decoded_instruction().handler_kind,
                consumed_instruction_cycle_count,
                post_instruction_dma_service_summary,
                step_collection,
                !instruction_requires_runtime_flush_after_read,
            )?;
        }

        if instruction_completes_no_bios_irq_handler_return(&instruction_step) {
            machine.no_bios_irq_handler_active = false;
            if !machine.complete_pending_no_bios_intr_wait_after_irq_handler_return()? {
                flush_active_tail_cycles_and_runtime_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut batched_active_cycle_count,
                    &mut instruction_runtime_window,
                    step_collection,
                )?;
                return Ok(None);
            }
        }

        if instruction_step.cycle_count() > *available_cycles {
            machine.arm7tdmi_cycle_overrun = instruction_step.cycle_count() - *available_cycles;
            *available_cycles = 0;
            flush_active_tail_cycles_and_runtime_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                &mut batched_active_cycle_count,
                &mut instruction_runtime_window,
                step_collection,
            )?;
            return Ok(None);
        }

        *available_cycles -= instruction_step.cycle_count();
        if instruction_runtime_window.is_exactly_full() {
            flush_active_tail_cycles_and_runtime_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                &mut batched_active_cycle_count,
                &mut instruction_runtime_window,
                step_collection,
            )?;
            return Ok(None);
        }

        if instruction_requires_runtime_flush_after_read {
            return next_active_block_tail_execution_source_from_carried_cursor_or_pending(
                machine,
                next_tail_cursor,
                pending_prepared_instruction_source.take(),
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                &mut instruction_runtime_window,
                step_collection,
            );
        }

        if *available_cycles == 0 {
            flush_active_tail_cycles_and_runtime_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                &mut batched_active_cycle_count,
                &mut instruction_runtime_window,
                step_collection,
            )?;
            return Ok(None);
        }

        remaining_op_count = remaining_op_count.saturating_sub(1);
        if !runtime_safe_tail_step_used_direct_safe_memory_plan {
            active_executable_span_candidate.consume_next_cursor(machine, next_tail_cursor.as_ref())?;
        }
        if let Some(next_cursor) = next_tail_cursor {
            if remaining_op_count > 0 {
                active_block_tail_cursor = next_cursor;
                register_only_run_setup_is_trusted = true;
                continue;
            }

            let next_remaining_op_count = next_cursor.remaining_runtime_safe_op_count();
            if next_remaining_op_count != 0 {
                if runtime_safe_tail_step_used_direct_safe_memory_plan {
                    machine
                        .arm7tdmi_performance_counters
                        .record_runtime_safe_active_block_tail_direct_safe_instruction_stitch();
                } else {
                    machine
                        .arm7tdmi_performance_counters
                        .record_runtime_safe_active_block_tail_generic_instruction_stitch();
                }
                active_block_tail_cursor = next_cursor;
                remaining_op_count = next_remaining_op_count;
                register_only_run_setup_is_trusted = true;
                continue;
            }
        } else if remaining_op_count > 0 {
            flush_active_tail_cycles_and_runtime_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                &mut batched_active_cycle_count,
                &mut instruction_runtime_window,
                step_collection,
            )?;
            return Ok(None);
        }

        return next_active_block_tail_execution_source_after_flushing_active_cycles(
            machine,
            next_tail_cursor,
            pending_prepared_instruction_source.take(),
            machine_step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            &mut batched_active_cycle_count,
            &mut instruction_runtime_window,
            step_collection,
        );
    }
}

fn try_execute_active_tail_prepared_bulk_memory_plan_run(
    machine: &mut GbaMachine,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    bulk_memory_plan: EffectGraphBulkMemoryPlan,
    runtime_safe_run_cycle_budget: u32,
) -> Result<Option<GbaMachineArm7tdmiActiveTailEffectRunDispatch>, DolrusError> {
    if bulk_memory_plan.is_noop() {
        return Ok(None);
    }

    machine
        .arm7tdmi_performance_counters
        .record_runtime_safe_active_block_tail_bulk_memory_plan_probe(bulk_memory_plan);
    let prepared_bulk_execution = match machine.guard_active_tail_bulk_memory_plan(bulk_memory_plan) {
        GbaMachineArm7tdmiBulkMemoryPlanGuardResult::NoPlan => return Ok(None),
        GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(snapshot) => {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_bulk_memory_plan_guard_pass();
            machine.try_execute_guarded_active_tail_bulk_memory_plan(bulk_memory_plan, snapshot)
        }
        GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(reason) => {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_bulk_memory_plan_guard_fail(reason);
            return Ok(None);
        }
    };

    let Some(prepared_bulk_run_step) =
        try_execute_prepared_bulk_memory_plan_execution_run(machine, active_block_tail_cursor, prepared_bulk_execution, runtime_safe_run_cycle_budget)?
    else {
        machine
            .arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback();
        return Ok(None);
    };

    Ok(Some(GbaMachineArm7tdmiActiveTailEffectRunDispatch::Run {
        step: Some(prepared_bulk_run_step),
        direct_memory_plan_was_active: false,
        prepared_instruction_source_after_run: None,
    }))
}

fn try_execute_prepared_bulk_memory_plan_execution_run(
    machine: &mut GbaMachine,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    prepared_bulk_execution: GbaMachineArm7tdmiBulkMemoryPlanExecutionResult,
    runtime_safe_run_cycle_budget: u32,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    match prepared_bulk_execution {
        GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::Fallback => Ok(None),
        GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedFill(prepared_fill) => {
            let Some(run_contract) = prepared_fill.try_build_run_contract(active_block_tail_cursor, runtime_safe_run_cycle_budget) else {
                return Ok(None);
            };
            machine.try_execute_prepared_bulk_fill_active_block_tail_run(run_contract)
        }
        GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedCopy(prepared_copy) => {
            let Some(run_contract) = prepared_copy.try_build_run_contract(active_block_tail_cursor, runtime_safe_run_cycle_budget) else {
                return Ok(None);
            };
            machine.try_execute_prepared_bulk_copy_active_block_tail_run(run_contract)
        }
    }
}

fn execute_active_tail_observed_effect_block_run(
    machine: &mut GbaMachine,
    active_executable_span_candidate: &mut GbaMachineArm7tdmiActiveTailExecutableSpanCandidate,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    effect_block_runs: GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns,
    runtime_safe_run_cycle_budget: u32,
    remaining_op_count: u16,
    has_static_prepared_entries: bool,
    register_only_run_setup_is_trusted: &mut bool,
) -> Result<GbaMachineArm7tdmiActiveTailEffectRunDispatch, DolrusError> {
    let pre_register_direct_safe_observation =
        active_executable_span_candidate.observe_direct_safe_cursor_before_register_only_probe(machine, active_block_tail_cursor)?;
    let direct_safe_executable_span_is_active = active_executable_span_candidate.should_skip_register_only_probe();
    let current_register_only_run_setup_is_trusted = if direct_safe_executable_span_is_active {
        false
    } else {
        core::mem::take(register_only_run_setup_is_trusted)
    };

    execute_active_tail_effect_block_run(
        machine,
        active_executable_span_candidate,
        active_block_tail_cursor,
        effect_block_runs,
        pre_register_direct_safe_observation,
        runtime_safe_run_cycle_budget,
        remaining_op_count,
        has_static_prepared_entries,
        current_register_only_run_setup_is_trusted,
    )
}

fn execute_active_tail_effect_block_run(
    machine: &mut GbaMachine,
    active_executable_span_candidate: &mut GbaMachineArm7tdmiActiveTailExecutableSpanCandidate,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    effect_block_runs: GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns,
    pre_register_direct_safe_observation: GbaMachineArm7tdmiPreRegisterDirectSafeObservation,
    runtime_safe_run_cycle_budget: u32,
    remaining_op_count: u16,
    has_static_prepared_entries: bool,
    register_only_run_setup_is_trusted: bool,
) -> Result<GbaMachineArm7tdmiActiveTailEffectRunDispatch, DolrusError> {
    let direct_memory_plan_was_active = active_executable_span_candidate.should_skip_register_only_probe();
    if direct_memory_plan_was_active {
        if active_executable_span_candidate.current_plan_needs_instruction_boundary_step() {
            return Ok(GbaMachineArm7tdmiActiveTailEffectRunDispatch::Run {
                step: None,
                direct_memory_plan_was_active,
                prepared_instruction_source_after_run: None,
            });
        }
        let (direct_memory_max_op_count, prepared_instruction_source_after_run) = if has_static_prepared_entries {
            active_tail_run_op_count_capped_before_prepared_entry_when_entries_exist(machine, &active_block_tail_cursor, remaining_op_count)
        } else {
            (remaining_op_count, None)
        };
        let (direct_safe_run_step, direct_safe_stop_reason) = active_executable_span_candidate
            .execute_direct_safe_cursor_span_run(machine, active_block_tail_cursor, runtime_safe_run_cycle_budget, direct_memory_max_op_count)?
            .into_parts();
        return Ok(match direct_safe_run_step {
            Some(direct_safe_run_step) => GbaMachineArm7tdmiActiveTailEffectRunDispatch::Run {
                step: Some(direct_safe_run_step),
                direct_memory_plan_was_active,
                prepared_instruction_source_after_run,
            },
            None if direct_safe_stop_reason.reached_runtime_budget() => GbaMachineArm7tdmiActiveTailEffectRunDispatch::DirectMemoryPlanBudgetExhausted,
            None => GbaMachineArm7tdmiActiveTailEffectRunDispatch::DirectMemoryPlanStoppedBeforeRun,
        });
    }

    if pre_register_direct_safe_observation.should_skip_register_only_probe() {
        return Ok(GbaMachineArm7tdmiActiveTailEffectRunDispatch::Run {
            step: None,
            direct_memory_plan_was_active,
            prepared_instruction_source_after_run: None,
        });
    }

    let register_tape_remaining_op_count = effect_block_runs
        .register_tape()
        .map_or(remaining_op_count, |executable_register_tape_run| {
            remaining_op_count.min(executable_register_tape_run.op_count())
        });
    let (register_tape_remaining_op_count, prepared_instruction_source_after_run) = if has_static_prepared_entries {
        active_tail_run_op_count_capped_before_prepared_entry_when_entries_exist(machine, &active_block_tail_cursor, register_tape_remaining_op_count)
    } else {
        (register_tape_remaining_op_count, None)
    };
    Ok(GbaMachineArm7tdmiActiveTailEffectRunDispatch::Run {
        step: machine.execute_register_only_cached_arm7tdmi_active_block_tail_run(
            active_block_tail_cursor,
            runtime_safe_run_cycle_budget,
            register_tape_remaining_op_count,
            register_only_run_setup_is_trusted,
        )?,
        direct_memory_plan_was_active,
        prepared_instruction_source_after_run,
    })
}

fn prepared_static_instruction_execution_source_for_active_tail_cursor_or_pending(
    machine: &mut GbaMachine,
    active_block_tail_cursor: &GbaMachineArm7tdmiActiveBlockTailCursor,
    pending_prepared_instruction_source: &mut Option<GbaMachineArm7tdmiInstructionExecutionSource>,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    if let Some(prepared_instruction_source) = pending_prepared_instruction_source.take()
        && prepared_static_instruction_execution_source_matches_active_tail_cursor(prepared_instruction_source, active_block_tail_cursor)
    {
        return Some(prepared_instruction_source);
    }

    prepared_static_instruction_execution_source_for_active_tail_cursor(
        machine,
        *active_block_tail_cursor,
        GbaMachineArm7tdmiPreparedStaticLookupRecording::Silent,
    )
}

fn prepared_static_instruction_execution_source_after_active_tail_run(
    prepared_instruction_source: Option<GbaMachineArm7tdmiInstructionExecutionSource>,
    next_tail_cursor: Option<&GbaMachineArm7tdmiActiveBlockTailCursor>,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    let prepared_instruction_source = prepared_instruction_source?;
    let next_tail_cursor = next_tail_cursor?;
    prepared_static_instruction_execution_source_matches_active_tail_cursor(prepared_instruction_source, next_tail_cursor)
        .then_some(prepared_instruction_source)
}

pub(super) fn prepared_static_direct_memory_poll_tail_source_after_direct_safe_active_tail_run(
    machine: &mut GbaMachine,
    next_tail_cursor: Option<&GbaMachineArm7tdmiActiveBlockTailCursor>,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    let next_tail_cursor = next_tail_cursor?;
    let poll_tail_source = prepared_static_direct_memory_poll_tail_source_for_execution_address(
        machine,
        next_tail_cursor.instruction_address(),
        next_tail_cursor.execution_mode(),
    )?;
    let prepared_instruction_source =
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(poll_tail_source).after_current_execution_guard();
    prepared_static_instruction_execution_source_matches_active_tail_cursor(prepared_instruction_source, next_tail_cursor)
        .then_some(prepared_instruction_source)
}

#[cfg(test)]
pub(super) fn active_tail_run_op_count_capped_before_prepared_entry(
    machine: &mut GbaMachine,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    run_op_count: u16,
) -> (u16, Option<GbaMachineArm7tdmiInstructionExecutionSource>) {
    if run_op_count <= 1 || !machine.has_static_arm7tdmi_prepared_entries() {
        return (run_op_count, None);
    }

    active_tail_run_op_count_capped_before_prepared_entry_when_entries_exist(machine, &active_block_tail_cursor, run_op_count)
}

fn active_tail_run_op_count_capped_before_prepared_entry_when_entries_exist(
    machine: &mut GbaMachine,
    active_block_tail_cursor: &GbaMachineArm7tdmiActiveBlockTailCursor,
    run_op_count: u16,
) -> (u16, Option<GbaMachineArm7tdmiInstructionExecutionSource>) {
    if run_op_count <= 1 {
        return (run_op_count, None);
    }

    let max_forward_lookup_op_count = run_op_count.min(ACTIVE_TAIL_PREPARED_STATIC_FORWARD_LOOKUP_OP_COUNT);
    if active_tail_forward_prepared_lookup_can_use_linear_page_scan(active_block_tail_cursor, max_forward_lookup_op_count) {
        if let Some((op_count_before_prepared_entry, prepared_instruction_source)) =
            first_runnable_linear_static_arm7tdmi_prepared_instruction_source_in_op_range(machine, active_block_tail_cursor, 1, max_forward_lookup_op_count)
        {
            return (op_count_before_prepared_entry, Some(prepared_instruction_source));
        }
    }

    for op_count_before_prepared_entry in 1..=max_forward_lookup_op_count.min(2) {
        if let Some((instruction_address, execution_mode)) =
            active_block_tail_cursor.trusted_instruction_address_and_mode_after_op_count(op_count_before_prepared_entry)
        {
            if let Some(prepared_instruction_source) =
                silent_prepared_static_instruction_execution_source_for_address_and_mode_when_entries_exist(machine, instruction_address, execution_mode)
            {
                return (op_count_before_prepared_entry, Some(prepared_instruction_source));
            }
            continue;
        }

        let Some((instruction_address, execution_mode)) =
            active_tail_run_instruction_address_and_mode_after_op_count(active_block_tail_cursor, op_count_before_prepared_entry, run_op_count)
        else {
            return (run_op_count, None);
        };
        if let Some(prepared_instruction_source) =
            silent_prepared_static_instruction_execution_source_for_address_and_mode_when_entries_exist(machine, instruction_address, execution_mode)
        {
            return (op_count_before_prepared_entry, Some(prepared_instruction_source));
        }
    }

    if let Some((op_count_before_prepared_entry, prepared_instruction_source)) =
        first_runnable_linear_static_arm7tdmi_prepared_instruction_source_in_op_range(machine, active_block_tail_cursor, 3, max_forward_lookup_op_count)
    {
        return (op_count_before_prepared_entry, Some(prepared_instruction_source));
    }

    (run_op_count, None)
}

fn first_runnable_linear_static_arm7tdmi_prepared_instruction_source_in_op_range(
    machine: &mut GbaMachine,
    active_block_tail_cursor: &GbaMachineArm7tdmiActiveBlockTailCursor,
    first_op_count: u16,
    max_op_count: u16,
) -> Option<(u16, GbaMachineArm7tdmiInstructionExecutionSource)> {
    let mut scan_first_op_count = first_op_count;
    loop {
        let (op_count_before_prepared_entry, prepared_static_source) = machine.first_linear_static_arm7tdmi_prepared_entry_source_in_op_range(
            active_block_tail_cursor.instruction_address(),
            active_block_tail_cursor.execution_mode(),
            scan_first_op_count,
            max_op_count,
        )?;
        if !machine
            .prepared_static_runtime_is_suppressed_for_execution_address(prepared_static_source.instruction_address(), prepared_static_source.execution_mode())
        {
            return Some((
                op_count_before_prepared_entry,
                GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_static_source).after_current_execution_guard(),
            ));
        }
        if let Some(poll_tail_source) = prepared_static_direct_memory_poll_tail_source_for_execution_address(
            machine,
            prepared_static_source.instruction_address(),
            prepared_static_source.execution_mode(),
        ) {
            return Some((
                op_count_before_prepared_entry,
                GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(poll_tail_source).after_current_execution_guard(),
            ));
        }
        scan_first_op_count = op_count_before_prepared_entry.checked_add(1)?;
        if scan_first_op_count > max_op_count {
            return None;
        }
    }
}

fn active_tail_forward_prepared_lookup_can_use_linear_page_scan(
    active_block_tail_cursor: &GbaMachineArm7tdmiActiveBlockTailCursor,
    max_forward_lookup_op_count: u16,
) -> bool {
    let checked_trusted_op_count = max_forward_lookup_op_count.min(2);
    if checked_trusted_op_count == 0 {
        return false;
    }
    let instruction_width = active_block_tail_cursor
        .execution_mode()
        .instruction_width_bytes();
    for op_count in 1..=checked_trusted_op_count {
        let Some((trusted_instruction_address, trusted_execution_mode)) =
            active_block_tail_cursor.trusted_instruction_address_and_mode_after_op_count(op_count)
        else {
            continue;
        };
        let Some(byte_offset) = u32::from(op_count).checked_mul(instruction_width) else {
            return false;
        };
        let Some(linear_instruction_address) = active_block_tail_cursor
            .instruction_address()
            .checked_add(byte_offset)
        else {
            return false;
        };
        if trusted_execution_mode != active_block_tail_cursor.execution_mode() || trusted_instruction_address != linear_instruction_address {
            return false;
        }
    }
    true
}

fn active_tail_run_instruction_address_and_mode_after_op_count(
    active_block_tail_cursor: &GbaMachineArm7tdmiActiveBlockTailCursor,
    op_count: u16,
    run_op_count: u16,
) -> Option<(u32, ArmExecutionMode)> {
    if let Some(instruction_address_and_mode) = active_block_tail_cursor.trusted_instruction_address_and_mode_after_op_count(op_count) {
        return Some(instruction_address_and_mode);
    }
    if op_count > run_op_count {
        return None;
    }
    let byte_offset = u32::from(op_count).checked_mul(
        active_block_tail_cursor
            .execution_mode()
            .instruction_width_bytes(),
    )?;
    Some((
        active_block_tail_cursor
            .instruction_address()
            .checked_add(byte_offset)?,
        active_block_tail_cursor.execution_mode(),
    ))
}

fn try_reopen_runtime_safe_tail_window_after_boundary(
    machine: &mut GbaMachine,
    instruction_runtime_window: &mut GbaMachineInstructionRuntimeWindow<'_>,
    available_cycles: u32,
) -> Result<bool, DolrusError> {
    if available_cycles == 0 || machine.arm7tdmi_low_power_state.is_some() {
        return Ok(false);
    }

    synchronize_arm7tdmi_irq_entry_delay(machine)?;
    if service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine)? {
        return Ok(false);
    }

    Ok(instruction_runtime_window
        .open_quiet_window(machine, available_cycles, true)?
        .is_some_and(instruction_runtime_quiet_window_allows_prebatching))
}

fn trusted_active_block_tail_source_after_flushing_active_cycles(
    machine: &mut GbaMachine,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    batched_active_cycle_count: &mut u32,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, batched_active_cycle_count)?;
    Ok(Some(GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(
        active_block_tail_cursor,
    )))
}

fn service_rejected_runtime_safe_tail_run_cycles(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    batched_active_cycle_count: &mut u32,
    instruction_runtime_window: &mut GbaMachineInstructionRuntimeWindow<'_>,
    consumed_run_cycle_count: u32,
    step_collection: GbaMachineStepCollection,
    record_runtime_boundary_deadline_fallback: bool,
) -> Result<(), DolrusError> {
    if record_runtime_boundary_deadline_fallback {
        machine
            .arm7tdmi_performance_counters
            .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::RuntimeBoundaryDeadline);
    }
    flush_active_tail_cycles_and_runtime_window(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        batched_active_cycle_count,
        instruction_runtime_window,
        step_collection,
    )?;
    instruction_runtime_window.service_rejected_cycles_with_proven_quiet_window(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        consumed_run_cycle_count,
        step_collection,
        GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::RuntimeSafeTailRun,
    )
}

fn service_rejected_runtime_safe_tail_instruction_boundaries(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    batched_active_cycle_count: &mut u32,
    instruction_runtime_window: &mut GbaMachineInstructionRuntimeWindow<'_>,
    instruction_step: &GbaMachineArm7tdmiInstructionStep,
    handler_kind: DecodedHandlerKind,
    consumed_instruction_cycle_count: u32,
    post_instruction_dma_service_summary: Option<GbaMachineDmaServiceSummary>,
    step_collection: GbaMachineStepCollection,
    record_runtime_boundary_deadline_fallback: bool,
) -> Result<(), DolrusError> {
    if record_runtime_boundary_deadline_fallback {
        machine
            .arm7tdmi_performance_counters
            .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::RuntimeBoundaryDeadline);
    }
    flush_active_tail_cycles_and_runtime_window(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        batched_active_cycle_count,
        instruction_runtime_window,
        step_collection,
    )?;
    instruction_runtime_window.service_instruction_boundaries(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        instruction_step,
        Some(handler_kind),
        None,
        consumed_instruction_cycle_count,
        post_instruction_dma_service_summary,
        step_collection,
        true,
    )
}

fn next_active_block_tail_execution_source_after_flushing_active_cycles(
    machine: &mut GbaMachine,
    active_block_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    pending_prepared_instruction_source: Option<GbaMachineArm7tdmiInstructionExecutionSource>,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    batched_active_cycle_count: &mut u32,
    instruction_runtime_window: &mut GbaMachineInstructionRuntimeWindow<'_>,
    step_collection: GbaMachineStepCollection,
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, batched_active_cycle_count)?;
    next_active_block_tail_execution_source_from_carried_cursor_or_pending(
        machine,
        active_block_tail_cursor,
        pending_prepared_instruction_source,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        instruction_runtime_window,
        step_collection,
    )
}

fn flush_active_tail_cycles_and_runtime_window(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    batched_active_cycle_count: &mut u32,
    instruction_runtime_window: &mut GbaMachineInstructionRuntimeWindow<'_>,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, batched_active_cycle_count)?;
    instruction_runtime_window.flush_with_proven_quiet_window(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        step_collection,
    )
}

pub(super) fn next_active_block_tail_execution_source_from_prechecked_carried_cursor(
    machine: &mut GbaMachine,
    active_block_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    instruction_runtime_window: &mut GbaMachineInstructionRuntimeWindow<'_>,
    step_collection: GbaMachineStepCollection,
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    let Some(active_block_tail_cursor) = active_block_tail_cursor else {
        instruction_runtime_window.flush_with_proven_quiet_window(
            machine,
            machine_step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            step_collection,
        )?;
        return Ok(None);
    };
    Ok(Some(active_block_tail_execution_source_from_cursor(active_block_tail_cursor)))
}

fn next_active_block_tail_execution_source_from_carried_cursor_or_pending(
    machine: &mut GbaMachine,
    active_block_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    pending_prepared_instruction_source: Option<GbaMachineArm7tdmiInstructionExecutionSource>,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    instruction_runtime_window: &mut GbaMachineInstructionRuntimeWindow<'_>,
    step_collection: GbaMachineStepCollection,
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    let Some(active_block_tail_cursor) = active_block_tail_cursor else {
        instruction_runtime_window.flush_with_proven_quiet_window(
            machine,
            machine_step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            step_collection,
        )?;
        return Ok(None);
    };
    let mut pending_prepared_instruction_source = pending_prepared_instruction_source;
    if machine.has_static_arm7tdmi_prepared_entries() {
        if let Some(prepared_instruction_source) = prepared_static_instruction_execution_source_for_active_tail_cursor_or_pending(
            machine,
            &active_block_tail_cursor,
            &mut pending_prepared_instruction_source,
        ) {
            instruction_runtime_window.flush_with_proven_quiet_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                step_collection,
            )?;
            cache_prepared_static_instruction_execution_source(machine, prepared_instruction_source);
            return Ok(Some(prepared_instruction_source));
        }
    }
    Ok(Some(active_block_tail_execution_source_from_cursor(active_block_tail_cursor)))
}

pub(super) fn try_execute_next_active_block_tail_instruction(
    machine: &mut GbaMachine,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
    if machine
        .arm7tdmi_register_file()
        .program_status_register()
        .try_privilege_mode()?
        == ArmPrivilegeMode::Irq
    {
        machine.arm7tdmi_low_power_state = None;
    }

    if machine.arm7tdmi_low_power_state.is_some() {
        machine
            .arm7tdmi_performance_counters
            .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::LowPowerOrIrq);
        return Ok(None);
    }

    synchronize_arm7tdmi_irq_entry_delay(machine)?;
    if service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine)? {
        machine
            .arm7tdmi_performance_counters
            .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::LowPowerOrIrq);
        return Ok(None);
    }

    machine.execute_next_arm7tdmi_instruction_from_active_block_tail_cursor(active_block_tail_cursor)
}

pub(super) fn execute_next_runtime_safe_active_block_tail_instruction(
    machine: &mut GbaMachine,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
    machine.execute_next_runtime_safe_arm7tdmi_instruction_from_active_block_tail_cursor(active_block_tail_cursor)
}

pub(super) fn try_execute_next_trusted_active_block_tail_instruction(
    machine: &mut GbaMachine,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
    if machine
        .arm7tdmi_register_file()
        .program_status_register()
        .try_privilege_mode()?
        == ArmPrivilegeMode::Irq
    {
        machine.arm7tdmi_low_power_state = None;
    }

    if machine.arm7tdmi_low_power_state.is_some() {
        machine
            .arm7tdmi_performance_counters
            .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::LowPowerOrIrq);
        return Ok(None);
    }

    synchronize_arm7tdmi_irq_entry_delay(machine)?;
    if service_pending_arm7tdmi_interrupt_request_if_delay_elapsed(machine)? {
        machine
            .arm7tdmi_performance_counters
            .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::LowPowerOrIrq);
        return Ok(None);
    }

    machine.execute_next_trusted_arm7tdmi_instruction_from_active_block_tail_cursor(active_block_tail_cursor)
}
