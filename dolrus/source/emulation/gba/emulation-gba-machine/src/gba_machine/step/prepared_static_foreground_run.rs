use common_types::ArenaHandle;

use crate::gba_machine::arm7tdmi_active_block_tail::{GbaMachineArm7tdmiActiveBlockTailRunStep, GbaMachineArm7tdmiRunAudioMmioReplayStep};
use crate::gba_machine::arm7tdmi_effect_block::{GbaMachineArm7tdmiPreparedExecutionBlockSpanMember, GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute};
use crate::gba_machine::arm7tdmi_instruction_addressing::instruction_address_for_execution;
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract;
use crate::gba_machine::arm7tdmi_prepared_static_execution_block_trusted_exit::GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit;
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiPreparedRuntimeSuppressionReason, GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
};

use super::prepared_static_block_memory_execution_block::{
    GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract,
    execute_prepared_static_block_memory_execution_block_run_after_trusted_entry_source_guard,
};
use super::prepared_static_control_execution_block::{
    GbaMachineArm7tdmiPreparedStaticControlExecutionBlockRunContract, execute_prepared_static_control_execution_block_run_after_entry_source_guard,
};
use super::prepared_static_direct_memory_execution_block::{
    GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract, GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailRunContract,
    GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource, execute_prepared_static_direct_memory_execution_block_run_after_entry_source_guard,
    execute_prepared_static_direct_memory_poll_tail_run, prepared_static_direct_memory_poll_tail_source_for_execution_address,
    prepared_static_direct_memory_source_supports_thumb_poll_loop,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;
use super::prepared_static_register_execution_block::{
    GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockRunContract, execute_prepared_static_register_execution_block_run_after_trusted_entry_source_guard,
};
use super::prepared_static_span_execution::{
    execute_prepared_static_execution_block_span_run_after_entry_source_guard,
    prepared_static_execution_block_cached_span_payload_handle_for_source_after_entry_source_guard,
    prepared_static_execution_block_span_run_contract_for_source_after_entry_source_guard,
};
use super::*;

pub(super) const GBA_ARM7TDMI_PREPARED_STATIC_MIN_SCALAR_SINGLETON_OP_COUNT: u16 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachinePreparedStaticForegroundRunOutcome {
    FallThroughToScalar,
    ContinueInstructionLoop,
    BreakInstructionLoop,
}

pub(super) struct GbaMachinePreparedStaticForegroundRunState<'a> {
    pub(super) current_instruction_source: &'a mut GbaMachineArm7tdmiInstructionExecutionSource,
    pub(super) available_cycles: &'a mut u32,
    pub(super) batched_instruction_runtime_cycle_count: u32,
    pub(super) batched_instruction_runtime_quiet_window: &'a mut GbaMachineLocalQuietWindowProof,
    pub(super) batched_prepared_static_runtime_cycle_count: &'a mut u32,
    pub(super) prepared_static_runtime_quiet_window: &'a mut GbaMachineLocalQuietWindowProof,
}

struct GbaMachinePreparedStaticForegroundRunFacts<'run> {
    cycle_count: u32,
    requires_runtime_flush_after_read: bool,
    requires_post_instruction_dma_service: bool,
    audio_mmio_replay_step: Option<&'run GbaMachineArm7tdmiRunAudioMmioReplayStep>,
}

pub(super) fn prepared_static_source_is_scalar_sized_singleton(prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource) -> bool {
    prepared_static_span_member_is_scalar_sized_singleton(prepared_static_source, prepared_static_source.entry_member())
}

fn prepared_static_span_member_is_scalar_sized_singleton(
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
) -> bool {
    if prepared_static_source.can_extend_span() {
        return false;
    }
    if span_member.is_dummy() || span_member.op_count() >= GBA_ARM7TDMI_PREPARED_STATIC_MIN_SCALAR_SINGLETON_OP_COUNT {
        return false;
    }
    span_member.register_or_control_noop_without_dynamic_control_exit()
}

fn prepared_static_trusted_successor_source_is_runtime_allowed(
    machine: &GbaMachine,
    successor_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> bool {
    let runtime_suppression =
        machine.prepared_static_runtime_suppression_for_execution_address(successor_source.instruction_address(), successor_source.execution_mode());
    if !runtime_suppression.is_suppressed() {
        return true;
    }
    let entry_member = successor_source.entry_member();
    if prepared_static_span_member_is_scalar_sized_singleton(successor_source, entry_member) {
        return false;
    }
    if !entry_member.is_dummy()
        && entry_member.foreground_entry_route() == GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::DirectMemoryEntry
        && runtime_suppression
            .source()
            .is_some_and(|suppression_source| match suppression_source.reason() {
                GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined
                | GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::CycleBudget => true,
                GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::RuntimeGuard => {
                    prepared_static_direct_memory_source_supports_thumb_poll_loop(machine, successor_source)
                }
                _ => false,
            })
    {
        return true;
    }
    runtime_suppression
        .source()
        .is_some_and(|suppression_source| suppression_source.reason() == GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined)
}

fn prepared_static_min_cycle_budget_for_poll_tail_source(
    machine: &GbaMachine,
    poll_tail_source: GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource,
    cycle_budget: u32,
) -> Option<u32> {
    prepared_static_min_cycle_budget_for_known_poll_loop_span_member_within_cycle_budget(machine, poll_tail_source.head_source().entry_member(), cycle_budget)
}

fn fall_through_scalar_for_unprofitable_prepared_static_scalar_run(
    machine: &mut GbaMachine,
    current_instruction_source: &mut GbaMachineArm7tdmiInstructionExecutionSource,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
) {
    machine.record_prepared_static_entry_runtime_reject_until_suppressed_for_source_with_suppression_source(
        prepared_static_source,
        GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
            GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
            span_member.entry_class(),
        ),
    );
    *current_instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(GbaMachineArm7tdmiStandardExecutionSource::new(
        prepared_static_source.instruction_address(),
        prepared_static_source.execution_mode(),
    ));
}

fn flush_prepared_static_runtime_window_batches(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    prepared_static_runtime_window: &mut GbaMachineInstructionRuntimeWindow<'_>,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    if !prepared_static_runtime_window.has_batched_cycles() {
        return Ok(());
    }

    let batched_prepared_static_cycle_count = prepared_static_runtime_window.batched_cycle_count();
    machine
        .arm7tdmi_performance_counters
        .record_prepared_static_runtime_batch_flush(batched_prepared_static_cycle_count);
    consume_machine_active_cycles(machine, arm7tdmi_step_summary, batched_prepared_static_cycle_count)?;
    prepared_static_runtime_window.flush_with_proven_quiet_window(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        step_collection,
    )
}

fn service_post_instruction_dma_after_prepared_static_run(
    machine: &mut GbaMachine,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    run_requires_post_instruction_dma_service: bool,
    step_collection: GbaMachineStepCollection,
) -> Result<Option<GbaMachineDmaServiceSummary>, DolrusError> {
    let post_instruction_dma_service_summary = if !run_requires_post_instruction_dma_service || machine.dma_controller.pending_channel().is_none() {
        None
    } else {
        Some(machine.service_all_pending_dma_transfers_with_audio_mmio_replay_summary_and_diagnostics(step_collection.collect_dma_service_diagnostics())?)
    };
    arm7tdmi_step_summary.serviced_dma_transfer_count = arm7tdmi_step_summary
        .serviced_dma_transfer_count
        .checked_add(post_instruction_dma_service_summary.map_or(0, GbaMachineDmaServiceSummary::serviced_transfer_count))
        .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI step serviced DMA transfer count overflowed after prepared static effect block run"))?;
    if step_collection.collect_dma_service_diagnostics()
        && let Some(post_instruction_dma_service_summary) = post_instruction_dma_service_summary
    {
        record_dma_service_summary_diagnostics(arm7tdmi_step_summary, post_instruction_dma_service_summary);
    }

    Ok(post_instruction_dma_service_summary)
}

fn record_prepared_static_foreground_run_facts<'run>(
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    prepared_static_runtime_window: &mut GbaMachineInstructionRuntimeWindow<'_>,
    prepared_run_step: &'run GbaMachineArm7tdmiActiveBlockTailRunStep,
    available_cycles: u32,
) -> Result<GbaMachinePreparedStaticForegroundRunFacts<'run>, DolrusError> {
    let run_cycle_count = prepared_run_step.cycle_count();
    if run_cycle_count == 0 {
        return Err(DolrusError::new(
            "gba machine ARM7TDMI timing recorded a zero-cycle prepared static effect block run",
        ));
    }
    arm7tdmi_step_summary.executed_instruction_count = arm7tdmi_step_summary
        .executed_instruction_count
        .checked_add(prepared_run_step.executed_instruction_count())
        .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI instruction count overflowed during prepared static effect block run"))?;
    if run_cycle_count > available_cycles {
        return Err(DolrusError::new("gba machine prepared static effect block exceeded its available cycle budget"));
    }
    if !prepared_static_runtime_window.can_batch_cycles(run_cycle_count)? {
        return Err(DolrusError::new("gba machine prepared static effect block exceeded its runtime window budget"));
    }

    Ok(GbaMachinePreparedStaticForegroundRunFacts {
        cycle_count: run_cycle_count,
        requires_runtime_flush_after_read: prepared_run_step.requires_runtime_flush_after_read(),
        requires_post_instruction_dma_service: prepared_run_step.requires_post_instruction_dma_service(),
        audio_mmio_replay_step: prepared_run_step.audio_mmio_replay_step(),
    })
}

fn complete_batched_prepared_static_foreground_run(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    prepared_static_runtime_window: &mut GbaMachineInstructionRuntimeWindow<'_>,
    current_instruction_source: &mut GbaMachineArm7tdmiInstructionExecutionSource,
    available_cycles: &mut u32,
    batched_instruction_runtime_cycle_count: u32,
    batched_instruction_runtime_quiet_window: &mut GbaMachineLocalQuietWindowProof,
    run_cycle_count: u32,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    carried_current_instruction_source: Option<GbaMachineArm7tdmiInstructionExecutionSource>,
    allow_current_source_reuse: bool,
    step_collection: GbaMachineStepCollection,
) -> Result<GbaMachinePreparedStaticForegroundRunOutcome, DolrusError> {
    prepared_static_runtime_window.record_batched_cycles(run_cycle_count, "gba machine batched prepared static runtime cycle count overflowed")?;
    *available_cycles -= run_cycle_count;

    let mut can_continue_with_prepared_static_runtime_proof = false;
    if prepared_static_runtime_window.has_remaining_cycle_budget(*available_cycles) {
        let has_carried_current_instruction_source = carried_current_instruction_source.is_some();
        *current_instruction_source = if let Some(carried_current_instruction_source) = carried_current_instruction_source {
            carried_current_instruction_source
        } else {
            match trusted_static_exit {
                Some(trusted_static_exit) => prepared_static_or_standard_instruction_execution_source_for_trusted_static_exit(machine, trusted_static_exit)?,
                None if allow_current_source_reuse && prepared_static_source_matches_current_execution(machine, prepared_static_source)? => {
                    GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_static_source).after_current_execution_guard()
                }
                None => prepared_static_or_standard_instruction_execution_source_for_current_execution(machine)?,
            }
        };
        let can_continue_prepared_source = (*current_instruction_source)
            .prepared_static_block_entry_source()
            .is_some()
            || (has_carried_current_instruction_source
                && matches!(
                    *current_instruction_source,
                    GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(_)
                        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(_)
                ));
        if can_continue_prepared_source {
            cache_prepared_static_instruction_execution_source(machine, *current_instruction_source);
            #[cfg(test)]
            {
                machine.arm7tdmi_prepared_static_runtime_quiet_window_reuse_count = machine
                    .arm7tdmi_prepared_static_runtime_quiet_window_reuse_count
                    .saturating_add(1);
            }
            return Ok(GbaMachinePreparedStaticForegroundRunOutcome::ContinueInstructionLoop);
        }
        can_continue_with_prepared_static_runtime_proof = batched_instruction_runtime_cycle_count == 0;
    }

    flush_prepared_static_runtime_window_batches(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        prepared_static_runtime_window,
        step_collection,
    )?;
    if can_continue_with_prepared_static_runtime_proof {
        *batched_instruction_runtime_quiet_window = prepared_static_runtime_window.quiet_window();
        if batched_instruction_runtime_quiet_window.cycle_count() != 0 {
            #[cfg(test)]
            {
                machine.arm7tdmi_prepared_static_scalar_runtime_quiet_window_reuse_count = machine
                    .arm7tdmi_prepared_static_scalar_runtime_quiet_window_reuse_count
                    .saturating_add(1);
            }
            return Ok(GbaMachinePreparedStaticForegroundRunOutcome::ContinueInstructionLoop);
        }
    }

    Ok(GbaMachinePreparedStaticForegroundRunOutcome::BreakInstructionLoop)
}

fn prepared_static_source_matches_current_execution(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> Result<bool, DolrusError> {
    let execution_mode = machine
        .arm7tdmi_register_file
        .program_status_register()
        .execution_mode();
    Ok(execution_mode == prepared_static_source.execution_mode()
        && instruction_address_for_execution(&machine.arm7tdmi_register_file, execution_mode)? == prepared_static_source.instruction_address())
}

fn prepared_static_source_matches_standard_execution_source(
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    standard_execution_source: GbaMachineArm7tdmiStandardExecutionSource,
) -> bool {
    prepared_static_source.instruction_address() == standard_execution_source.instruction_address()
        && prepared_static_source.execution_mode() == standard_execution_source.execution_mode()
}

fn prepared_static_poll_tail_source_matches_standard_execution_source(
    poll_tail_source: GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource,
    standard_execution_source: GbaMachineArm7tdmiStandardExecutionSource,
) -> bool {
    poll_tail_source.instruction_address() == standard_execution_source.instruction_address()
        && poll_tail_source.execution_mode() == standard_execution_source.execution_mode()
}

fn trusted_static_exit_successor_source_matches_current_execution(
    successor_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> bool {
    successor_source.instruction_address() == instruction_address && successor_source.execution_mode() == execution_mode
}

fn execute_prepared_static_span_run_contract_if_runnable_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract>,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let Some(run_contract) = run_contract else {
        return Ok(None);
    };
    if !run_contract.is_runnable() {
        return Ok(None);
    }
    execute_prepared_static_execution_block_span_run_after_entry_source_guard(machine, &run_contract)
}

fn execute_prepared_static_span_run_for_source_after_entry_source_guard(
    machine: &mut GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    prepared_static_span_payload_handle_for_run: Option<ArenaHandle>,
    prepared_static_runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    if let Some(prepared_static_span_payload_handle_for_run) = prepared_static_span_payload_handle_for_run {
        return execute_prepared_static_span_run_contract_if_runnable_after_entry_source_guard(
            machine,
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::from_payload_handle(
                machine,
                prepared_static_span_payload_handle_for_run,
                prepared_static_runtime_window_lease,
            ),
        );
    }
    let Some(span_run_contract) = prepared_static_execution_block_span_run_contract_for_source_after_entry_source_guard(
        machine,
        prepared_static_source,
        prepared_static_runtime_window_lease,
    ) else {
        return Ok(None);
    };
    execute_prepared_static_execution_block_span_run_after_entry_source_guard(machine, &span_run_contract)
}

fn execute_prepared_static_register_or_span_foreground_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    entry_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    prepared_static_span_payload_handle_for_run: Option<ArenaHandle>,
    prepared_static_runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let prepared_static_span_payload_handle_for_run = prepared_static_span_payload_handle_for_run
        .unwrap_or_else(|| prepared_static_execution_block_cached_span_payload_handle_for_source_after_entry_source_guard(machine, prepared_static_source));
    let prepared_static_span_payload_for_run = machine.prepared_static_span_execution_block_payload_ref_for_handle(prepared_static_span_payload_handle_for_run);
    if prepared_static_source.can_extend_span() && (prepared_static_span_payload_for_run.is_dummy() || !prepared_static_span_payload_for_run.is_register_only())
    {
        return execute_prepared_static_span_run_contract_if_runnable_after_entry_source_guard(
            machine,
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::from_payload_handle(
                machine,
                prepared_static_span_payload_handle_for_run,
                prepared_static_runtime_window_lease,
            ),
        );
    }

    if prepared_static_span_payload_for_run.is_dummy() || prepared_static_span_payload_for_run.is_register_only() {
        let payload_handle = entry_member.prepared_register_execution_payload_handle();
        let Some(register_run_contract) = GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockRunContract::from_payload_handle(
            machine,
            payload_handle,
            prepared_static_runtime_window_lease,
        ) else {
            return Ok(None);
        };
        return execute_prepared_static_register_execution_block_run_after_trusted_entry_source_guard(machine, &register_run_contract);
    }

    execute_prepared_static_span_run_contract_if_runnable_after_entry_source_guard(
        machine,
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::from_payload_handle(
            machine,
            prepared_static_span_payload_handle_for_run,
            prepared_static_runtime_window_lease,
        ),
    )
}

fn cache_prepared_static_successor_source_for_trusted_static_exit(
    machine: &mut GbaMachine,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
) {
    let Some(trusted_static_exit) = trusted_static_exit else {
        return;
    };
    let Some(successor_source) = trusted_static_exit.successor_source() else {
        return;
    };
    if !trusted_static_exit_successor_source_matches_current_execution(
        successor_source,
        trusted_static_exit.instruction_address(),
        trusted_static_exit.execution_mode(),
    ) || !prepared_static_trusted_successor_source_is_runtime_allowed(machine, successor_source)
    {
        return;
    }

    *machine.arm7tdmi_cached_prepared_static_source = successor_source;
}

pub(super) fn prepared_static_or_standard_instruction_execution_source_for_trusted_static_exit(
    machine: &mut GbaMachine,
    trusted_static_exit: GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit,
) -> Result<GbaMachineArm7tdmiInstructionExecutionSource, DolrusError> {
    let instruction_address = trusted_static_exit.instruction_address();
    let execution_mode = trusted_static_exit.execution_mode();
    if let Some(successor_source) = trusted_static_exit.successor_source()
        && trusted_static_exit_successor_source_matches_current_execution(successor_source, instruction_address, execution_mode)
        && prepared_static_trusted_successor_source_is_runtime_allowed(machine, successor_source)
    {
        #[cfg(any(test, debug_assertions))]
        {
            let current_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
            if current_execution_source.instruction_address() != instruction_address || current_execution_source.execution_mode() != execution_mode {
                return prepared_static_or_standard_instruction_execution_source_for_current_execution(machine);
            }
        }
        *machine.arm7tdmi_cached_prepared_static_source = successor_source;
        return Ok(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(successor_source).after_current_execution_guard());
    }
    if let Some(cached_source) = cached_prepared_static_instruction_execution_source_for_address_and_mode(
        machine,
        instruction_address,
        execution_mode,
        GbaMachineArm7tdmiPreparedStaticLookupRecording::Silent,
    ) {
        #[cfg(any(test, debug_assertions))]
        {
            let current_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
            if current_execution_source.instruction_address() != instruction_address || current_execution_source.execution_mode() != execution_mode {
                return prepared_static_or_standard_instruction_execution_source_for_current_execution(machine);
            }
        }
        return Ok(cached_source.after_current_execution_guard());
    }
    let current_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
    if current_execution_source.instruction_address() != instruction_address || current_execution_source.execution_mode() != execution_mode {
        return prepared_static_or_standard_instruction_execution_source_for_current_execution(machine);
    }
    if machine.prepared_static_runtime_is_suppressed_for_execution_address(instruction_address, execution_mode)
        && let Some(poll_tail_source) = prepared_static_direct_memory_poll_tail_source_for_execution_address(machine, instruction_address, execution_mode)
    {
        return Ok(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(poll_tail_source).after_current_execution_guard());
    }
    Ok(prepared_static_or_standard_instruction_execution_source_for_standard_execution_source(
        machine,
        GbaMachineArm7tdmiStandardExecutionSource::new(instruction_address, execution_mode),
    ))
}

pub(super) fn try_execute_prepared_static_foreground_run(
    machine: &mut GbaMachine,
    machine_step_outcome: &mut GbaMachineStepOutcome,
    arm7tdmi_step_summary: &mut GbaMachineArm7tdmiStepSummary,
    runtime_boundary_accumulator: &mut GbaMachineRuntimeBoundaryAccumulator,
    state: GbaMachinePreparedStaticForegroundRunState<'_>,
    step_collection: GbaMachineStepCollection,
) -> Result<GbaMachinePreparedStaticForegroundRunOutcome, DolrusError> {
    if let Some(poll_tail_source) = (*state.current_instruction_source).prepared_static_direct_memory_poll_tail_source() {
        if (*state.current_instruction_source).has_current_execution_guard() {
            #[cfg(any(test, debug_assertions))]
            {
                let standard_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
                if !prepared_static_poll_tail_source_matches_standard_execution_source(poll_tail_source, standard_execution_source) {
                    *state.current_instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source);
                    return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
                }
            }
        } else {
            let standard_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
            if !prepared_static_poll_tail_source_matches_standard_execution_source(poll_tail_source, standard_execution_source) {
                *state.current_instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source);
                return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
            }
        }
        if prepared_static_min_cycle_budget_for_poll_tail_source(machine, poll_tail_source, *state.available_cycles).is_none() {
            *state.current_instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(
                GbaMachineArm7tdmiStandardExecutionSource::new(poll_tail_source.instruction_address(), poll_tail_source.execution_mode()),
            );
            return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
        }
        let mut prepared_static_runtime_window =
            GbaMachineInstructionRuntimeWindow::new(state.batched_prepared_static_runtime_cycle_count, 0, state.prepared_static_runtime_quiet_window);
        prepared_static_runtime_window.open_quiet_window(machine, *state.available_cycles, true)?;
        let prepared_static_cycle_budget = prepared_static_runtime_window.cycle_budget(*state.available_cycles);
        #[cfg(test)]
        let prepared_static_runtime_window_lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region_with_stop_kind(
            prepared_static_cycle_budget,
            prepared_static_runtime_window_lease_stop_kind(prepared_static_runtime_window.quiet_window()),
        );
        #[cfg(not(test))]
        let prepared_static_runtime_window_lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(prepared_static_cycle_budget);
        let prepared_static_min_cycle_budget = prepared_static_refreshed_min_cycle_budget_for_known_poll_loop_span_member_within_cycle_budget(
            machine,
            poll_tail_source.head_source().entry_member(),
            prepared_static_cycle_budget,
        )?;
        let prepared_run_step = if prepared_static_min_cycle_budget.is_some() {
            GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailRunContract::from_tail_source(poll_tail_source, prepared_static_runtime_window_lease)
                .map(|run_contract| execute_prepared_static_direct_memory_poll_tail_run(machine, &run_contract))
                .transpose()?
                .flatten()
        } else {
            None
        };
        let Some(prepared_run_step) = prepared_run_step else {
            if prepared_static_min_cycle_budget.is_none()
                && prepared_static_cycle_budget < *state.available_cycles
                && prepared_static_runtime_window.has_batched_cycles()
            {
                flush_prepared_static_runtime_window_batches(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut prepared_static_runtime_window,
                    step_collection,
                )?;
                return Ok(if *state.available_cycles == 0 {
                    GbaMachinePreparedStaticForegroundRunOutcome::BreakInstructionLoop
                } else {
                    GbaMachinePreparedStaticForegroundRunOutcome::ContinueInstructionLoop
                });
            }
            if prepared_static_runtime_window.has_batched_cycles() {
                flush_prepared_static_runtime_window_batches(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    &mut prepared_static_runtime_window,
                    step_collection,
                )?;
            } else if state.batched_instruction_runtime_cycle_count == 0 {
                *state.batched_instruction_runtime_quiet_window = prepared_static_runtime_window.quiet_window();
            }
            *state.current_instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(
                GbaMachineArm7tdmiStandardExecutionSource::new(poll_tail_source.instruction_address(), poll_tail_source.execution_mode()),
            );
            return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
        };

        let prepared_run_facts = record_prepared_static_foreground_run_facts(
            arm7tdmi_step_summary,
            &mut prepared_static_runtime_window,
            prepared_run_step.active_block_tail_run_step(),
            *state.available_cycles,
        )?;
        let post_instruction_dma_service_summary = service_post_instruction_dma_after_prepared_static_run(
            machine,
            arm7tdmi_step_summary,
            prepared_run_facts.requires_post_instruction_dma_service,
            step_collection,
        )?;
        let post_instruction_dma_service_did_work = post_instruction_dma_service_summary.is_some_and(|summary| !summary.matches_idle_summary());
        if prepared_run_facts.audio_mmio_replay_step.is_some() || prepared_run_facts.requires_runtime_flush_after_read || post_instruction_dma_service_did_work
        {
            flush_prepared_static_runtime_window_batches(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                &mut prepared_static_runtime_window,
                step_collection,
            )?;
            consume_machine_active_cycles(machine, arm7tdmi_step_summary, prepared_run_facts.cycle_count)?;
            if let Some(run_audio_mmio_replay_step) = prepared_run_facts.audio_mmio_replay_step {
                service_prepared_run_audio_mmio_replay_runtime_boundaries(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    run_audio_mmio_replay_step,
                    prepared_run_facts.cycle_count,
                    post_instruction_dma_service_summary,
                    step_collection,
                    Some(state.prepared_static_runtime_quiet_window),
                )?;
            } else {
                prepared_static_runtime_window.service_rejected_cycles_with_proven_quiet_window(
                    machine,
                    machine_step_outcome,
                    arm7tdmi_step_summary,
                    runtime_boundary_accumulator,
                    prepared_run_facts.cycle_count,
                    step_collection,
                    GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::BatchedInstructionRuntime,
                )?;
            }
            *state.available_cycles -= prepared_run_facts.cycle_count;
            cache_prepared_static_successor_source_for_trusted_static_exit(machine, prepared_run_step.trusted_static_exit());
            return Ok(GbaMachinePreparedStaticForegroundRunOutcome::BreakInstructionLoop);
        }

        let carried_poll_tail_source = if prepared_run_step.trusted_static_exit().is_none() {
            poll_tail_source
                .continuation_for_current_execution(machine)?
                .map(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail)
                .map(GbaMachineArm7tdmiInstructionExecutionSource::after_current_execution_guard)
        } else {
            None
        };
        return complete_batched_prepared_static_foreground_run(
            machine,
            machine_step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            &mut prepared_static_runtime_window,
            &mut *state.current_instruction_source,
            &mut *state.available_cycles,
            state.batched_instruction_runtime_cycle_count,
            &mut *state.batched_instruction_runtime_quiet_window,
            prepared_run_facts.cycle_count,
            poll_tail_source.head_source(),
            prepared_run_step.trusted_static_exit(),
            carried_poll_tail_source,
            false,
            step_collection,
        );
    }
    let Some(prepared_static_source) = (*state.current_instruction_source).prepared_static_block_entry_source() else {
        return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
    };
    if (*state.current_instruction_source).has_current_execution_guard() {
        #[cfg(any(test, debug_assertions))]
        {
            let standard_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
            if !prepared_static_source_matches_standard_execution_source(prepared_static_source, standard_execution_source) {
                *state.current_instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source);
                return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
            }
        }
    } else {
        let standard_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
        if !prepared_static_source_matches_standard_execution_source(prepared_static_source, standard_execution_source) {
            *state.current_instruction_source = GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source);
            return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
        }
    }
    let entry_member = prepared_static_source.entry_member();

    if prepared_static_span_member_is_scalar_sized_singleton(prepared_static_source, entry_member) {
        fall_through_scalar_for_unprofitable_prepared_static_scalar_run(machine, &mut *state.current_instruction_source, prepared_static_source, entry_member);
        return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
    }
    let Some(prepared_static_base_min_cycle_budget) =
        prepared_static_base_min_cycle_budget_for_span_member_within_cycle_budget(machine, entry_member, *state.available_cycles)
    else {
        return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
    };
    let mut prepared_static_span_payload_handle_for_run = None;
    if prepared_static_source.can_extend_span() && entry_member.foreground_entry_route() == GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::RegisterOrSpan
    {
        let cached_prepared_static_span_payload_handle =
            prepared_static_execution_block_cached_span_payload_handle_for_source_after_entry_source_guard(machine, prepared_static_source);
        let cached_prepared_static_span_payload =
            machine.prepared_static_span_execution_block_payload_ref_for_handle(cached_prepared_static_span_payload_handle);
        if cached_prepared_static_span_payload.is_scalar_sized_register_or_control_only(GBA_ARM7TDMI_PREPARED_STATIC_MIN_SCALAR_SINGLETON_OP_COUNT) {
            fall_through_scalar_for_unprofitable_prepared_static_scalar_run(
                machine,
                &mut *state.current_instruction_source,
                prepared_static_source,
                entry_member,
            );
            return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
        }
        prepared_static_span_payload_handle_for_run = Some(cached_prepared_static_span_payload_handle);
    }

    let mut prepared_static_runtime_window =
        GbaMachineInstructionRuntimeWindow::new(state.batched_prepared_static_runtime_cycle_count, 0, state.prepared_static_runtime_quiet_window);
    prepared_static_runtime_window.open_quiet_window(machine, *state.available_cycles, true)?;
    let prepared_static_cycle_budget = prepared_static_runtime_window.cycle_budget(*state.available_cycles);
    #[cfg(test)]
    let prepared_static_runtime_window_lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region_with_stop_kind(
        prepared_static_cycle_budget,
        prepared_static_runtime_window_lease_stop_kind(prepared_static_runtime_window.quiet_window()),
    );
    #[cfg(not(test))]
    let prepared_static_runtime_window_lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(prepared_static_cycle_budget);
    let prepared_static_min_cycle_budget = if prepared_static_min_cycle_budget_needs_refreshed_check(entry_member) {
        prepared_static_refreshed_min_cycle_budget_for_span_member_within_cycle_budget(machine, entry_member, prepared_static_cycle_budget)?
    } else if prepared_static_cycle_budget < prepared_static_base_min_cycle_budget {
        None
    } else {
        Some(prepared_static_base_min_cycle_budget)
    };
    let prepared_run_step = if prepared_static_min_cycle_budget.is_some() {
        match entry_member.foreground_entry_route() {
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::BlockMemoryEntry => {
                let payload_handle = entry_member.prepared_block_memory_execution_payload_handle();
                if let Some(block_memory_run_contract) = GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract::from_payload_handle(
                    machine,
                    payload_handle,
                    prepared_static_runtime_window_lease,
                ) {
                    execute_prepared_static_block_memory_execution_block_run_after_trusted_entry_source_guard(machine, &block_memory_run_contract)?
                } else {
                    None
                }
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::DirectMemoryEntry => {
                let payload_handle = entry_member.prepared_direct_memory_execution_payload_handle();
                if let Some(direct_memory_run_contract) = GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract::from_payload_handle(
                    machine,
                    payload_handle,
                    prepared_static_runtime_window_lease,
                ) {
                    execute_prepared_static_direct_memory_execution_block_run_after_entry_source_guard(machine, &direct_memory_run_contract)?
                } else {
                    None
                }
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::ControlEntry => {
                let payload_handle = entry_member.prepared_control_execution_payload_handle();
                if let Some(control_run_contract) = GbaMachineArm7tdmiPreparedStaticControlExecutionBlockRunContract::from_payload_handle(
                    machine,
                    payload_handle,
                    prepared_static_runtime_window_lease,
                ) {
                    execute_prepared_static_control_execution_block_run_after_entry_source_guard(machine, &control_run_contract)?
                } else {
                    None
                }
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::Span => execute_prepared_static_span_run_for_source_after_entry_source_guard(
                machine,
                prepared_static_source,
                prepared_static_span_payload_handle_for_run,
                prepared_static_runtime_window_lease,
            )?,
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::RegisterOrSpan => {
                execute_prepared_static_register_or_span_foreground_run_after_entry_source_guard(
                    machine,
                    prepared_static_source,
                    entry_member,
                    prepared_static_span_payload_handle_for_run,
                    prepared_static_runtime_window_lease,
                )?
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::None => None,
        }
    } else {
        None
    };

    let Some(prepared_run_step) = prepared_run_step else {
        if prepared_static_min_cycle_budget.is_some() {
            machine.record_prepared_static_entry_runtime_reject_for_source(prepared_static_source, prepared_static_cycle_budget);
        } else if prepared_static_cycle_budget < *state.available_cycles && prepared_static_runtime_window.has_batched_cycles() {
            flush_prepared_static_runtime_window_batches(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                &mut prepared_static_runtime_window,
                step_collection,
            )?;
            return Ok(if *state.available_cycles == 0 {
                GbaMachinePreparedStaticForegroundRunOutcome::BreakInstructionLoop
            } else {
                GbaMachinePreparedStaticForegroundRunOutcome::ContinueInstructionLoop
            });
        }
        if prepared_static_runtime_window.has_batched_cycles() {
            flush_prepared_static_runtime_window_batches(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                &mut prepared_static_runtime_window,
                step_collection,
            )?;
        } else if state.batched_instruction_runtime_cycle_count == 0 {
            *state.batched_instruction_runtime_quiet_window = prepared_static_runtime_window.quiet_window();
        }
        return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
    };

    let prepared_run_facts = record_prepared_static_foreground_run_facts(
        arm7tdmi_step_summary,
        &mut prepared_static_runtime_window,
        prepared_run_step.active_block_tail_run_step(),
        *state.available_cycles,
    )?;
    let post_instruction_dma_service_summary = service_post_instruction_dma_after_prepared_static_run(
        machine,
        arm7tdmi_step_summary,
        prepared_run_facts.requires_post_instruction_dma_service,
        step_collection,
    )?;

    let post_instruction_dma_service_did_work = post_instruction_dma_service_summary.is_some_and(|summary| !summary.matches_idle_summary());
    if prepared_run_facts.audio_mmio_replay_step.is_some() || prepared_run_facts.requires_runtime_flush_after_read || post_instruction_dma_service_did_work {
        flush_prepared_static_runtime_window_batches(
            machine,
            machine_step_outcome,
            arm7tdmi_step_summary,
            runtime_boundary_accumulator,
            &mut prepared_static_runtime_window,
            step_collection,
        )?;
        consume_machine_active_cycles(machine, arm7tdmi_step_summary, prepared_run_facts.cycle_count)?;
        if let Some(run_audio_mmio_replay_step) = prepared_run_facts.audio_mmio_replay_step {
            service_prepared_run_audio_mmio_replay_runtime_boundaries(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                run_audio_mmio_replay_step,
                prepared_run_facts.cycle_count,
                post_instruction_dma_service_summary,
                step_collection,
                Some(state.prepared_static_runtime_quiet_window),
            )?;
        } else {
            prepared_static_runtime_window.service_rejected_cycles_with_proven_quiet_window(
                machine,
                machine_step_outcome,
                arm7tdmi_step_summary,
                runtime_boundary_accumulator,
                prepared_run_facts.cycle_count,
                step_collection,
                GbaMachineArm7tdmiRejectedProofRuntimeFlushSource::BatchedInstructionRuntime,
            )?;
        }
        *state.available_cycles -= prepared_run_facts.cycle_count;
        cache_prepared_static_successor_source_for_trusted_static_exit(machine, prepared_run_step.trusted_static_exit());
        return Ok(GbaMachinePreparedStaticForegroundRunOutcome::BreakInstructionLoop);
    }

    complete_batched_prepared_static_foreground_run(
        machine,
        machine_step_outcome,
        arm7tdmi_step_summary,
        runtime_boundary_accumulator,
        &mut prepared_static_runtime_window,
        &mut *state.current_instruction_source,
        &mut *state.available_cycles,
        state.batched_instruction_runtime_cycle_count,
        &mut *state.batched_instruction_runtime_quiet_window,
        prepared_run_facts.cycle_count,
        prepared_static_source,
        prepared_run_step.trusted_static_exit(),
        None,
        true,
        step_collection,
    )
}
