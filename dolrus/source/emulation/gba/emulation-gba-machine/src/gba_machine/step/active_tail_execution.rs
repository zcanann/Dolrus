use emulation_common_effect_graph::{EffectGraphBulkMemoryPlanFootprints, EffectGraphPreparedEffectGroupMemberPayloadRef};

use super::super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::super::arm7tdmi_bulk_memory_plan_execution::GbaMachineArm7tdmiBulkMemoryPlanExecutionResult;
use super::super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardResult;
use super::super::arm7tdmi_effect_block::GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns;
use super::super::arm7tdmi_executable_span::{GbaMachineArm7tdmiActiveTailExecutableSpanCandidate, GbaMachineArm7tdmiPreRegisterDirectSafeObservation};
use super::super::arm7tdmi_prepared_effect_group_payload::{
    GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload, GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload,
};
use super::super::arm7tdmi_prepared_effect_group_serial_build_plan::GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan;
use super::super::arm7tdmi_prepared_effect_group_serial_executor::GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor;
use super::*;

enum GbaMachineArm7tdmiActiveTailEffectRunDispatch {
    Run {
        step: Option<GbaMachineArm7tdmiActiveBlockTailRunStep>,
        direct_memory_plan_was_active: bool,
    },
    DirectMemoryPlanBudgetExhausted,
    DirectMemoryPlanStoppedBeforeRun,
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
    let initial_effect_block_runs = machine.executable_effect_block_runs_for_active_tail_cursor(active_block_tail_cursor);
    let mut pending_effect_block_runs = Some(initial_effect_block_runs);
    let mut register_only_run_setup_is_trusted = initial_effect_block_runs.register_tape().is_some();
    let mut prepared_bulk_memory_group_plan = GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan::default();
    if initial_effect_block_runs.runtime_safe_op_count() != 0 {
        remaining_op_count = remaining_op_count.min(initial_effect_block_runs.runtime_safe_op_count());
    }
    let mut active_executable_span_candidate = GbaMachineArm7tdmiActiveTailExecutableSpanCandidate::default();
    loop {
        if prepared_static_instruction_execution_source_for_instruction_address(
            machine,
            active_block_tail_cursor.instruction_address(),
            active_block_tail_cursor.execution_mode(),
            false,
            false,
        )
        .is_some()
        {
            flush_active_tail_cycles_and_runtime_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                &mut batched_active_cycle_count,
                &mut instruction_runtime_window,
                step_collection,
            )?;
            return Ok(prepared_static_instruction_execution_source_for_instruction_address(
                machine,
                active_block_tail_cursor.instruction_address(),
                active_block_tail_cursor.execution_mode(),
                true,
                true,
            ));
        }

        let effect_block_runs = pending_effect_block_runs
            .take()
            .unwrap_or_else(|| machine.executable_effect_block_runs_for_active_tail_cursor(active_block_tail_cursor));
        let mut prepared_bulk_fill_run_contract = None;
        let mut prepared_bulk_copy_run_contract = None;
        let mut prepared_bulk_execution_was_prepared = false;
        machine
            .arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_preproved_runtime_safe_cursor_hit(effect_block_runs.runtime_safe_op_count());
        let bulk_memory_plan = effect_block_runs.bulk_memory_plan();
        if !bulk_memory_plan.is_noop() {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_bulk_memory_plan_probe(bulk_memory_plan);
            match machine.guard_active_tail_bulk_memory_plan(bulk_memory_plan) {
                GbaMachineArm7tdmiBulkMemoryPlanGuardResult::NoPlan => {}
                GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(snapshot) => {
                    machine
                        .arm7tdmi_performance_counters
                        .record_runtime_safe_active_block_tail_bulk_memory_plan_guard_pass();
                    match machine.try_execute_guarded_active_tail_bulk_memory_plan(bulk_memory_plan, snapshot) {
                        GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::Fallback => {}
                        GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedFill(prepared_fill) => {
                            prepared_bulk_execution_was_prepared = true;
                            if let Some(prepared_fill_run_contract) = prepared_fill.try_build_run_contract(active_block_tail_cursor) {
                                let _prepared_fill_execution = prepared_fill_run_contract.prepared_fill();
                                let _prepared_fill_executed_instruction_count = prepared_fill_run_contract.executed_instruction_count();
                                prepared_bulk_fill_run_contract = Some(prepared_fill_run_contract);
                            }
                        }
                        GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedCopy(prepared_copy) => {
                            prepared_bulk_execution_was_prepared = true;
                            if let Some(prepared_copy_run_contract) = prepared_copy.try_build_run_contract(active_block_tail_cursor) {
                                let _prepared_copy_execution = prepared_copy_run_contract.prepared_copy();
                                let _prepared_copy_executed_instruction_count = prepared_copy_run_contract.executed_instruction_count();
                                prepared_bulk_copy_run_contract = Some(prepared_copy_run_contract);
                            }
                        }
                    }
                }
                GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(reason) => {
                    machine
                        .arm7tdmi_performance_counters
                        .record_runtime_safe_active_block_tail_bulk_memory_plan_guard_fail(reason);
                }
            }
        }
        let runtime_safe_run_cycle_budget = instruction_runtime_window.cycle_budget(*available_cycles);
        let mut executed_prepared_bulk_memory_plan_footprints = EffectGraphBulkMemoryPlanFootprints::default();
        let mut executed_prepared_bulk_memory_payload = GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::default();
        let prepared_bulk_fill_effect_run_dispatch = if let Some(prepared_bulk_fill_run_contract) = prepared_bulk_fill_run_contract {
            machine
                .try_execute_prepared_bulk_fill_active_block_tail_run(prepared_bulk_fill_run_contract, runtime_safe_run_cycle_budget)?
                .map(|prepared_bulk_fill_run_step| {
                    let prepared_fill = prepared_bulk_fill_run_contract.prepared_fill();
                    executed_prepared_bulk_memory_plan_footprints = prepared_fill.footprints();
                    executed_prepared_bulk_memory_payload = GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(
                        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_fill(
                            active_block_tail_cursor.instruction_address(),
                            prepared_fill.transfer_byte_count().min(u64::from(u32::MAX)) as u32,
                            prepared_fill.destination_start_address(),
                            prepared_fill.data_value(),
                            prepared_fill.access_width().byte_count() as u8,
                            prepared_fill.transfer_count(),
                        ),
                    );
                    GbaMachineArm7tdmiActiveTailEffectRunDispatch::Run {
                        step: Some(prepared_bulk_fill_run_step),
                        direct_memory_plan_was_active: false,
                    }
                })
        } else {
            None
        };
        let prepared_bulk_copy_effect_run_dispatch = if prepared_bulk_fill_effect_run_dispatch.is_none() {
            if let Some(prepared_bulk_copy_run_contract) = prepared_bulk_copy_run_contract {
                machine
                    .try_execute_prepared_bulk_copy_active_block_tail_run(prepared_bulk_copy_run_contract, runtime_safe_run_cycle_budget)?
                    .map(|prepared_bulk_copy_run_step| {
                        let prepared_copy = prepared_bulk_copy_run_contract.prepared_copy();
                        executed_prepared_bulk_memory_plan_footprints = prepared_copy.footprints();
                        executed_prepared_bulk_memory_payload = GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(
                            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_copy(
                                active_block_tail_cursor.instruction_address(),
                                prepared_copy.transfer_byte_count().min(u64::from(u32::MAX)) as u32,
                                prepared_copy.source_start_address(),
                                prepared_copy.destination_start_address(),
                                prepared_copy.access_width().byte_count() as u8,
                                prepared_copy.transfer_count(),
                                prepared_copy.data_register_index(),
                            ),
                        );
                        GbaMachineArm7tdmiActiveTailEffectRunDispatch::Run {
                            step: Some(prepared_bulk_copy_run_step),
                            direct_memory_plan_was_active: false,
                        }
                    })
            } else {
                None
            }
        } else {
            None
        };
        if prepared_bulk_execution_was_prepared && prepared_bulk_fill_effect_run_dispatch.is_none() && prepared_bulk_copy_effect_run_dispatch.is_none() {
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback();
        }
        let effect_run_dispatch = if let Some(prepared_bulk_fill_effect_run_dispatch) = prepared_bulk_fill_effect_run_dispatch {
            prepared_bulk_fill_effect_run_dispatch
        } else if let Some(prepared_bulk_copy_effect_run_dispatch) = prepared_bulk_copy_effect_run_dispatch {
            prepared_bulk_copy_effect_run_dispatch
        } else {
            let executable_direct_memory_plan_observation = active_executable_span_candidate.observe_executable_direct_memory_plan_before_register_only_probe(
                machine,
                active_block_tail_cursor,
                effect_block_runs.direct_memory_plan(),
            )?;
            let pre_register_direct_safe_observation = if executable_direct_memory_plan_observation.should_skip_register_only_probe() {
                executable_direct_memory_plan_observation
            } else {
                active_executable_span_candidate.observe_direct_safe_cursor_before_register_only_probe(machine, active_block_tail_cursor)?
            };
            let direct_safe_executable_span_is_active = active_executable_span_candidate.should_skip_register_only_probe();
            let current_register_only_run_setup_is_trusted = if direct_safe_executable_span_is_active {
                false
            } else {
                core::mem::take(&mut register_only_run_setup_is_trusted)
            };
            execute_active_tail_effect_block_run(
                machine,
                &mut active_executable_span_candidate,
                active_block_tail_cursor,
                effect_block_runs,
                pre_register_direct_safe_observation,
                runtime_safe_run_cycle_budget,
                remaining_op_count,
                current_register_only_run_setup_is_trusted,
            )?
        };
        let (runtime_safe_tail_run_step, direct_safe_executable_span_is_active) = match effect_run_dispatch {
            GbaMachineArm7tdmiActiveTailEffectRunDispatch::Run {
                step,
                direct_memory_plan_was_active,
            } => (step, direct_memory_plan_was_active),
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
            if executed_prepared_bulk_memory_plan_footprints.is_noop() {
                finalize_prepared_bulk_memory_group_plan(machine, &mut prepared_bulk_memory_group_plan);
            } else {
                let prepared_bulk_group_member_payload_ref = EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(
                    u64::from(active_block_tail_cursor.instruction_address()),
                    runtime_safe_tail_run_step
                        .executed_instruction_count()
                        .min(u32::from(u16::MAX)) as u16,
                );
                let append_outcome = prepared_bulk_memory_group_plan.append_serial_member(
                    prepared_bulk_group_member_payload_ref,
                    executed_prepared_bulk_memory_payload,
                    &executed_prepared_bulk_memory_plan_footprints.footprints(),
                );
                machine
                    .arm7tdmi_performance_counters
                    .record_runtime_safe_active_block_tail_bulk_memory_plan_group_append_outcome(append_outcome);
                if append_outcome.is_rejected() {
                    finalize_prepared_bulk_memory_group_plan(machine, &mut prepared_bulk_memory_group_plan);
                    let restart_outcome = prepared_bulk_memory_group_plan.append_serial_member(
                        prepared_bulk_group_member_payload_ref,
                        executed_prepared_bulk_memory_payload,
                        &executed_prepared_bulk_memory_plan_footprints.footprints(),
                    );
                    machine
                        .arm7tdmi_performance_counters
                        .record_runtime_safe_active_block_tail_bulk_memory_plan_group_append_outcome(restart_outcome);
                }
            }
            machine
                .arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_preproved_runtime_safe_run(
                    runtime_safe_tail_run_step
                        .executed_instruction_count()
                        .min(u32::from(effect_block_runs.runtime_safe_op_count())),
                );
            if prepared_effect_block_entry {
                machine
                    .arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(runtime_safe_tail_run_step.executed_instruction_count());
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
                    .saturating_add(runtime_safe_tail_run_step.executed_instruction_count());
            }
            let run_requires_runtime_flush_after_read = runtime_safe_tail_run_step.requires_runtime_flush_after_read();
            let run_requires_post_instruction_dma_service = runtime_safe_tail_run_step.requires_post_instruction_dma_service();
            let mut run_next_tail_cursor = runtime_safe_tail_run_step.next_tail_cursor();
            arm7tdmi_step_summary.executed_instruction_count = arm7tdmi_step_summary
                .executed_instruction_count
                .checked_add(runtime_safe_tail_run_step.executed_instruction_count())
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
            let executed_run_op_count = u16::try_from(runtime_safe_tail_run_step.executed_instruction_count())
                .map_err(|_| DolrusError::new("gba machine runtime-safe tail run instruction count exceeded tail op range"))?;
            remaining_op_count = remaining_op_count.saturating_sub(executed_run_op_count);
            if !run_can_stay_batched {
                return next_active_block_tail_execution_source_from_carried_cursor(
                    machine,
                    run_next_tail_cursor,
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
                return next_active_block_tail_execution_source_from_carried_cursor(
                    machine,
                    run_next_tail_cursor,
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

        finalize_prepared_bulk_memory_group_plan(machine, &mut prepared_bulk_memory_group_plan);
        let runtime_safe_tail_step_used_direct_safe_memory_plan = active_block_tail_cursor.memory_plan_kind() != GbaMachineArm7tdmiBlockMemoryPlanKind::None;
        let runtime_safe_tail_step = if runtime_safe_tail_step_used_direct_safe_memory_plan {
            active_executable_span_candidate.observe_direct_safe_cursor(machine, active_block_tail_cursor)?;
            if active_executable_span_candidate.should_skip_register_only_probe() {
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

        if instruction_step.audio_mmio_replay_plan().is_some() {
            return Err(DolrusError::new(
                "gba machine runtime-safe active-tail loop unexpectedly produced an audio MMIO replay plan",
            ));
        }

        let consumed_instruction_cycle_count = instruction_step.cycle_count().min(*available_cycles);
        batched_active_cycle_count = batched_active_cycle_count
            .checked_add(consumed_instruction_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine runtime-safe tail active cycle count overflowed"))?;
        let instruction_can_stay_batched = !instruction_requires_runtime_flush_after_read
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
            return next_active_block_tail_execution_source_from_carried_cursor(
                machine,
                next_tail_cursor,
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
            active_executable_span_candidate.consume_next_cursor(machine, next_tail_cursor)?;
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
            machine_step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            &mut batched_active_cycle_count,
            &mut instruction_runtime_window,
            step_collection,
        );
    }
}

fn finalize_prepared_bulk_memory_group_plan(
    machine: &mut GbaMachine,
    prepared_bulk_memory_group_plan: &mut GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan,
) {
    let serial_handoff = prepared_bulk_memory_group_plan.serial_handoff();
    if let Some(serial_bulk_memory_plan) = GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::try_build_bulk_execution_plan(serial_handoff) {
        if let Ok(serial_bulk_memory_commit_validation_outcome) = machine.execute_prepared_effect_group_serial_bulk_memory_plan(serial_bulk_memory_plan, false)
        {
            if serial_bulk_memory_commit_validation_outcome.is_rejected() {
                machine
                    .arm7tdmi_performance_counters
                    .record_runtime_safe_active_block_tail_bulk_memory_plan_group_serial_bulk_memory_commit_validation_reject(
                        serial_bulk_memory_commit_validation_outcome.reject_reason(),
                    );
            }
        }
    }
    machine
        .arm7tdmi_performance_counters
        .record_runtime_safe_active_block_tail_bulk_memory_plan_group_serial_handoff(serial_handoff);
    prepared_bulk_memory_group_plan.reset();
}

fn execute_active_tail_effect_block_run(
    machine: &mut GbaMachine,
    active_executable_span_candidate: &mut GbaMachineArm7tdmiActiveTailExecutableSpanCandidate,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    effect_block_runs: GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns,
    pre_register_direct_safe_observation: GbaMachineArm7tdmiPreRegisterDirectSafeObservation,
    runtime_safe_run_cycle_budget: u32,
    remaining_op_count: u16,
    register_only_run_setup_is_trusted: bool,
) -> Result<GbaMachineArm7tdmiActiveTailEffectRunDispatch, DolrusError> {
    let direct_memory_plan_was_active = active_executable_span_candidate.should_skip_register_only_probe();
    if direct_memory_plan_was_active {
        let (direct_safe_run_step, direct_safe_stop_reason) = active_executable_span_candidate
            .execute_direct_safe_cursor_span_run(machine, active_block_tail_cursor, runtime_safe_run_cycle_budget, remaining_op_count)?
            .into_parts();
        return Ok(match direct_safe_run_step {
            Some(direct_safe_run_step) => GbaMachineArm7tdmiActiveTailEffectRunDispatch::Run {
                step: Some(direct_safe_run_step),
                direct_memory_plan_was_active,
            },
            None if direct_safe_stop_reason.reached_runtime_budget() => GbaMachineArm7tdmiActiveTailEffectRunDispatch::DirectMemoryPlanBudgetExhausted,
            None => GbaMachineArm7tdmiActiveTailEffectRunDispatch::DirectMemoryPlanStoppedBeforeRun,
        });
    }

    if pre_register_direct_safe_observation.should_skip_register_only_probe() {
        return Ok(GbaMachineArm7tdmiActiveTailEffectRunDispatch::Run {
            step: None,
            direct_memory_plan_was_active,
        });
    }

    let register_tape_remaining_op_count = effect_block_runs
        .register_tape()
        .map_or(remaining_op_count, |executable_register_tape_run| {
            remaining_op_count.min(executable_register_tape_run.op_count())
        });
    Ok(GbaMachineArm7tdmiActiveTailEffectRunDispatch::Run {
        step: machine.execute_register_only_cached_arm7tdmi_active_block_tail_run(
            active_block_tail_cursor,
            runtime_safe_run_cycle_budget,
            register_tape_remaining_op_count,
            register_only_run_setup_is_trusted,
        )?,
        direct_memory_plan_was_active,
    })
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
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    batched_active_cycle_count: &mut u32,
    instruction_runtime_window: &mut GbaMachineInstructionRuntimeWindow<'_>,
    step_collection: GbaMachineStepCollection,
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    flush_runtime_safe_active_block_tail_active_cycles(machine, arm7tdmi_step_summary, batched_active_cycle_count)?;
    next_active_block_tail_execution_source_from_carried_cursor(
        machine,
        active_block_tail_cursor,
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

pub(super) fn next_active_block_tail_execution_source_from_carried_cursor(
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
    if prepared_static_instruction_execution_source_for_instruction_address(
        machine,
        active_block_tail_cursor.instruction_address(),
        active_block_tail_cursor.execution_mode(),
        false,
        false,
    )
    .is_some()
    {
        instruction_runtime_window.flush_with_proven_quiet_window(
            machine,
            machine_step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            step_collection,
        )?;
        return Ok(prepared_static_instruction_execution_source_for_instruction_address(
            machine,
            active_block_tail_cursor.instruction_address(),
            active_block_tail_cursor.execution_mode(),
            true,
            true,
        ));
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
