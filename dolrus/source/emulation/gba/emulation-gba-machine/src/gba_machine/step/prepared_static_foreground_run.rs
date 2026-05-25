use crate::gba_machine::arm7tdmi_active_block_tail::{GbaMachineArm7tdmiActiveBlockTailRunStep, GbaMachineArm7tdmiRunAudioMmioReplayStep};
use crate::gba_machine::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedExecutionBlockSpanHead, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    GbaMachineArm7tdmiPreparedMemoryEntryKind, static_fallthrough_program_counter_for_prepared_entry,
};
use crate::gba_machine::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionBackendKind;
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass, GbaMachineArm7tdmiPreparedRuntimeSuppressionReason, GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
};

use super::prepared_static_direct_memory_execution_block::execute_prepared_static_direct_memory_single_execution_block_span_member_run_after_entry_source_guard;
use super::prepared_static_execution_block_trusted_exit::GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit;
use super::prepared_static_terminal_pair_execution_block::execute_prepared_static_terminal_pair_execution_block_span_member_run_after_entry_source_guard;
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachinePreparedStaticForegroundRunContract {
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
    entry_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    is_terminal_pair_candidate: bool,
}

impl GbaMachinePreparedStaticForegroundRunContract {
    fn from_prepared_static_source(prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource) -> Option<Self> {
        let span_head = prepared_static_source.span_head();
        let entry_member = span_head.member();
        if entry_member.is_dummy() {
            return None;
        }
        Some(Self {
            prepared_static_source,
            span_head,
            entry_member,
            is_terminal_pair_candidate: prepared_static_span_head_is_terminal_pair_candidate(span_head),
        })
    }

    fn prepared_static_source(self) -> GbaMachineArm7tdmiPreparedStaticBlockEntrySource {
        self.prepared_static_source
    }

    fn span_head(self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanHead {
        self.span_head
    }

    fn entry_member(self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
        self.entry_member
    }

    fn successor_member(self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
        self.span_head.successor_member()
    }

    fn can_extend_span(self) -> bool {
        self.span_head.can_extend_span()
    }

    fn is_terminal_pair_candidate(self) -> bool {
        self.is_terminal_pair_candidate
    }

    fn is_scalar_sized_singleton(self) -> bool {
        prepared_static_span_head_is_scalar_sized_singleton(self.span_head)
    }

    fn should_check_extended_span_profitability(self) -> bool {
        self.can_extend_span()
            && (!self.is_terminal_pair_candidate() || prepared_static_span_head_pair_is_scalar_sized_register_or_control_only(self.span_head))
    }
}

pub(super) fn prepared_static_entry_class_for_backend(
    backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind
) -> GbaMachineArm7tdmiPreparedEffectBlockEntryClass {
    match backend_kind {
        GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly => GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
        GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory => GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
        GbaMachineArm7tdmiPreparedExecutionBackendKind::Control => GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown,
    }
}

pub(super) fn prepared_static_span_head_is_scalar_sized_singleton(span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead) -> bool {
    if span_head.can_extend_span() {
        return false;
    }
    let span_member = span_head.member();
    if span_member.is_dummy() || span_member.op_count() >= GBA_ARM7TDMI_PREPARED_STATIC_MIN_SCALAR_SINGLETON_OP_COUNT {
        return false;
    }
    if !span_member.memory_entry_kind().is_noop() {
        return false;
    }
    matches!(
        span_member.backend_kind(),
        GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly | GbaMachineArm7tdmiPreparedExecutionBackendKind::Control
    )
}

fn prepared_static_span_is_scalar_sized_register_or_control_only(span: &GbaMachineArm7tdmiPreparedExecutionBlockSpan) -> bool {
    if span.is_empty() || span.count() == 0 {
        return false;
    }
    let mut member_index = 0_u16;
    let mut op_count = 0_u16;
    while member_index < span.count() {
        let span_member = span.member_at_offset(member_index);
        if span_member.is_dummy() || !span_member.memory_entry_kind().is_noop() {
            return false;
        }
        if !matches!(
            span_member.backend_kind(),
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly | GbaMachineArm7tdmiPreparedExecutionBackendKind::Control
        ) {
            return false;
        }
        let Some(next_op_count) = op_count.checked_add(span_member.op_count()) else {
            return false;
        };
        op_count = next_op_count;
        if op_count >= GBA_ARM7TDMI_PREPARED_STATIC_MIN_SCALAR_SINGLETON_OP_COUNT {
            return false;
        }
        member_index = member_index.saturating_add(1);
    }
    true
}

fn prepared_static_span_member_is_scalar_sized_register_or_control_only(span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember) -> bool {
    if span_member.is_dummy() || !span_member.memory_entry_kind().is_noop() {
        return false;
    }
    matches!(
        span_member.backend_kind(),
        GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly | GbaMachineArm7tdmiPreparedExecutionBackendKind::Control
    )
}

fn prepared_static_span_head_pair_is_scalar_sized_register_or_control_only(span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead) -> bool {
    if !span_head.can_extend_span() {
        return false;
    }
    let first_member = span_head.member();
    let successor_member = span_head.successor_member();
    if !prepared_static_span_member_is_scalar_sized_register_or_control_only(first_member)
        || !prepared_static_span_member_is_scalar_sized_register_or_control_only(successor_member)
    {
        return false;
    }
    first_member
        .op_count()
        .checked_add(successor_member.op_count())
        .is_some_and(|op_count| op_count < GBA_ARM7TDMI_PREPARED_STATIC_MIN_SCALAR_SINGLETON_OP_COUNT)
}

fn prepared_static_span_member_has_expected_static_fallthrough(span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember) -> bool {
    let exit_contract = span_member.exit_contract();
    exit_contract.is_static_fallthrough()
        && exit_contract.fallthrough_program_counter()
            == static_fallthrough_program_counter_for_prepared_entry(span_member.instruction_address(), span_member.execution_mode(), span_member.op_count())
}

fn prepared_static_span_head_is_terminal_pair_candidate(span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead) -> bool {
    if !span_head.can_extend_span() {
        return false;
    }
    let terminal_member = span_head.successor_member();
    !terminal_member.is_dummy()
        && terminal_member.exit_contract().has_dynamic_exit()
        && !prepared_static_span_member_has_expected_static_fallthrough(terminal_member)
}

fn fall_through_scalar_for_unprofitable_prepared_static_scalar_run(
    machine: &mut GbaMachine,
    current_instruction_source: &mut GbaMachineArm7tdmiInstructionExecutionSource,
    run_contract: GbaMachinePreparedStaticForegroundRunContract,
    available_cycles: u32,
) {
    let prepared_static_source = run_contract.prepared_static_source();
    let span_member = run_contract.entry_member();
    machine.record_prepared_static_entry_runtime_reject_for_source_with_suppression_source(
        prepared_static_source,
        available_cycles,
        GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
            GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
            prepared_static_entry_class_for_backend(span_member.backend_kind()),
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
    step_collection: GbaMachineStepCollection,
) -> Result<GbaMachinePreparedStaticForegroundRunOutcome, DolrusError> {
    prepared_static_runtime_window.record_batched_cycles(run_cycle_count, "gba machine batched prepared static runtime cycle count overflowed")?;
    *available_cycles -= run_cycle_count;

    let mut can_continue_with_prepared_static_runtime_proof = false;
    if prepared_static_runtime_window.has_remaining_cycle_budget(*available_cycles) {
        *current_instruction_source = match trusted_static_exit {
            Some(trusted_static_exit) => prepared_static_or_standard_instruction_execution_source_for_trusted_static_exit(machine, trusted_static_exit)?,
            None if prepared_static_source_matches_current_execution(machine, prepared_static_source)? => {
                GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_static_source)
            }
            None => prepared_static_or_standard_instruction_execution_source_for_current_execution(machine)?,
        };
        if (*current_instruction_source)
            .prepared_static_block_entry_source()
            .is_some()
        {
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
    let current_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
    Ok(current_execution_source.instruction_address() == prepared_static_source.instruction_address()
        && current_execution_source.execution_mode() == prepared_static_source.execution_mode())
}

fn prepared_static_or_standard_instruction_execution_source_for_trusted_static_exit(
    machine: &mut GbaMachine,
    trusted_static_exit: GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit,
) -> Result<GbaMachineArm7tdmiInstructionExecutionSource, DolrusError> {
    let instruction_address = trusted_static_exit.instruction_address();
    let execution_mode = trusted_static_exit.execution_mode();
    let current_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
    if current_execution_source.instruction_address() != instruction_address || current_execution_source.execution_mode() != execution_mode {
        return prepared_static_or_standard_instruction_execution_source_for_current_execution(machine);
    }
    if let Some(successor_source) = trusted_static_exit.successor_source()
        && !machine.prepared_static_runtime_is_suppressed_for_execution_address(instruction_address, execution_mode)
    {
        *machine.arm7tdmi_cached_prepared_static_source = successor_source;
        return Ok(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(successor_source));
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
    let Some(prepared_static_source) = (*state.current_instruction_source).prepared_static_block_entry_source() else {
        return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
    };
    let Some(run_contract) = GbaMachinePreparedStaticForegroundRunContract::from_prepared_static_source(prepared_static_source) else {
        return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
    };

    if run_contract.is_scalar_sized_singleton() {
        fall_through_scalar_for_unprofitable_prepared_static_scalar_run(machine, &mut *state.current_instruction_source, run_contract, *state.available_cycles);
        return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
    }
    let mut prepared_static_span_for_run = None;
    if run_contract.should_check_extended_span_profitability() {
        let prepared_static_span = prepared_static_execution_block_span_for_head(machine, run_contract.span_head());
        if prepared_static_span_is_scalar_sized_register_or_control_only(&prepared_static_span) {
            fall_through_scalar_for_unprofitable_prepared_static_scalar_run(
                machine,
                &mut *state.current_instruction_source,
                run_contract,
                *state.available_cycles,
            );
            return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
        }
        prepared_static_span_for_run = Some(prepared_static_span);
    }
    let Some(prepared_static_min_cycle_budget) =
        prepared_static_min_cycle_budget_for_span_member_within_cycle_budget(machine, run_contract.entry_member(), *state.available_cycles)
    else {
        return Ok(GbaMachinePreparedStaticForegroundRunOutcome::FallThroughToScalar);
    };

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
    let prepared_run_step = if prepared_static_cycle_budget < prepared_static_min_cycle_budget {
        None
    } else if !run_contract.can_extend_span() {
        if run_contract.entry_member().memory_entry_kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory {
            execute_prepared_static_direct_memory_single_execution_block_span_member_run_after_entry_source_guard(
                machine,
                run_contract.entry_member(),
                prepared_static_runtime_window_lease,
            )?
        } else {
            let prepared_static_span = prepared_static_execution_block_span_for_head(machine, run_contract.span_head());
            if let Some(span_run_contract) =
                prepared_static_execution_block_span_run_contract_for_span(prepared_static_span, prepared_static_runtime_window_lease)
            {
                execute_prepared_static_execution_block_span_run_after_entry_source_guard(machine, &span_run_contract)?
            } else {
                None
            }
        }
    } else if run_contract.is_terminal_pair_candidate() {
        execute_prepared_static_terminal_pair_execution_block_span_member_run_after_entry_source_guard(
            machine,
            run_contract.entry_member(),
            run_contract.successor_member(),
            prepared_static_runtime_window_lease,
        )?
    } else {
        let prepared_static_span =
            prepared_static_span_for_run.unwrap_or_else(|| prepared_static_execution_block_span_for_head(machine, run_contract.span_head()));
        if let Some(span_run_contract) = prepared_static_execution_block_span_run_contract_for_span(prepared_static_span, prepared_static_runtime_window_lease)
        {
            execute_prepared_static_execution_block_span_run_after_entry_source_guard(machine, &span_run_contract)?
        } else {
            None
        }
    };

    let Some(prepared_run_step) = prepared_run_step else {
        if prepared_static_cycle_budget >= prepared_static_min_cycle_budget {
            machine.record_prepared_static_entry_runtime_reject_for_source(prepared_static_source, prepared_static_cycle_budget);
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
        run_contract.prepared_static_source(),
        prepared_run_step.trusted_static_exit(),
        step_collection,
    )
}
