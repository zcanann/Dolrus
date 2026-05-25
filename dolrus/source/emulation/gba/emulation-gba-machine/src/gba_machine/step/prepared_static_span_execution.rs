use common_errors::DolrusError;
use common_types::ArenaHandle;
use emulation_common_effect_graph_representations::{EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract};

use super::GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT;
use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::{GbaMachineArm7tdmiActiveBlockTailRunStep, GbaMachineArm7tdmiRunAudioMmioReplayStep};
use crate::gba_machine::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute, GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
    GbaMachineArm7tdmiPreparedExecutionBlockSpanMember, GbaMachineArm7tdmiPreparedMemoryEntryKind,
};
use crate::gba_machine::arm7tdmi_prepared_bulk_execution::{
    GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract, GbaMachineArm7tdmiPreparedStaticBulkFillRunContract,
    GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract,
};
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticEntryContract,
    GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
    GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
};
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass, GbaMachineArm7tdmiPreparedRuntimeSuppressionReason, GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
};
use emulation_arm_core::ArmExecutionMode;

const GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT_USIZE: usize = GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT as usize;
const RUNTIME_BOUNDARY_FLUSH_SUPPRESSION_SOURCE: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
    GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::RuntimeBoundaryFlush,
    GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown,
);

#[cfg(test)]
pub(super) fn prepared_static_execution_block_span_head_for_source(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanHead {
    machine.static_prepared_execution_block_span_head_for_source(prepared_static_source)
}

pub(super) fn prepared_static_execution_block_span_for_head(
    machine: &GbaMachine,
    span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
    machine.static_prepared_execution_block_span_for_head(span_head, GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT)
}

pub(super) fn prepared_static_execution_block_span_run_contract_for_span(
    span: GbaMachineArm7tdmiPreparedExecutionBlockSpan,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract> {
    if !runtime_window_lease.has_cycle_budget() || span.first_handle().is_dummy() || span.is_empty() {
        return None;
    }
    let span_run_contract = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::new(span, runtime_window_lease);
    if span_run_contract.span_descriptor().is_empty() {
        return None;
    }
    Some(span_run_contract)
}

#[cfg(test)]
pub(super) fn prepared_static_execution_block_span_run_contract_for_source(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract> {
    let span_head = prepared_static_execution_block_span_head_for_source(machine, prepared_static_source);
    let span = prepared_static_execution_block_span_for_head(machine, span_head);
    prepared_static_execution_block_span_run_contract_for_span(span, runtime_window_lease)
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts {
    total_cycle_count: u32,
    total_executed_instruction_count: u32,
    executed_block_count: u16,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit>,
    requires_runtime_flush_after_read: bool,
    requires_post_instruction_dma_service: bool,
    audio_mmio_replay_step: Option<GbaMachineArm7tdmiRunAudioMmioReplayStep>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit {
    static_exit_program_counter: u32,
    execution_mode: ArmExecutionMode,
    successor_source: Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource>,
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit {
    const fn new(
        static_exit_program_counter: u32,
        execution_mode: ArmExecutionMode,
    ) -> Self {
        Self {
            static_exit_program_counter,
            execution_mode,
            successor_source: None,
        }
    }

    const fn with_successor_source(
        self,
        successor_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    ) -> Self {
        Self {
            static_exit_program_counter: self.static_exit_program_counter,
            execution_mode: self.execution_mode,
            successor_source: Some(successor_source),
        }
    }

    pub(super) const fn instruction_address(self) -> u32 {
        self.static_exit_program_counter
            .wrapping_sub(self.execution_mode.instruction_width_bytes().wrapping_mul(2))
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn successor_source(self) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
        self.successor_source
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunStep {
    active_block_tail_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit>,
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunStep {
    fn new(
        active_block_tail_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep,
        trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit>,
    ) -> Self {
        Self {
            active_block_tail_run_step,
            trusted_static_exit,
        }
    }

    pub(super) const fn active_block_tail_run_step(&self) -> &GbaMachineArm7tdmiActiveBlockTailRunStep {
        &self.active_block_tail_run_step
    }

    pub(super) const fn trusted_static_exit(&self) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit> {
        self.trusted_static_exit
    }

    #[cfg(test)]
    const fn into_active_block_tail_run_step(self) -> GbaMachineArm7tdmiActiveBlockTailRunStep {
        self.active_block_tail_run_step
    }
}

struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    prepared_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract {
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    exit_contract: EffectGraphPreparedExitContract,
    prepared_direct_memory_payload_handle: ArenaHandle,
    direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit>,
    op_count: u16,
}

impl GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract {
    fn from_singleton_span_member_after_entry_source_guard(
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        if span_member.is_dummy()
            || span_member.block_op_offset() != 0
            || span_member.memory_entry_kind() != GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
            || !runtime_window_lease.has_cycle_budget()
        {
            return None;
        }

        let op_count = span_member.op_count();
        if op_count == 0 {
            return None;
        }

        Some(Self {
            entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract::trusted_span_member(span_member, runtime_window_lease),
            memory_effect_layout: span_member.memory_effect_layout(),
            exit_contract: span_member.exit_contract(),
            prepared_direct_memory_payload_handle: span_member.prepared_direct_memory_payload_handle(),
            direct_memory_payload_route: span_member.direct_memory_payload_route(),
            trusted_static_exit: trusted_static_exit_for_span_member(span_member),
            op_count,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract {
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    span_member_run_contract: GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    static_bulk_run_contract: GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract,
}

impl GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract {
    fn fill_run_contract(&self) -> Option<&GbaMachineArm7tdmiPreparedStaticBulkFillRunContract> {
        self.static_bulk_run_contract.as_fill()
    }

    fn copy_run_contract(&self) -> Option<&GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract> {
        self.static_bulk_run_contract.as_copy()
    }
}

#[derive(Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanFillRunAccumulator {
    combined_fill_run_contract: Option<GbaMachineArm7tdmiPreparedStaticBulkFillRunContract>,
    member_run_contracts:
        [Option<GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract>; GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT_USIZE],
    member_count: u16,
}

impl GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanFillRunAccumulator {
    fn try_record_next(
        &mut self,
        member_run_contract: GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract>, DolrusError> {
        let combined_fill_run_contract = {
            let Some(fill_run_contract) = member_run_contract.fill_run_contract() else {
                return Ok(Some(member_run_contract));
            };
            let Some(combined_fill_run_contract) = (match self.combined_fill_run_contract {
                Some(combined_fill_run_contract) => combined_fill_run_contract.try_append_fill(*fill_run_contract),
                None => Some(*fill_run_contract),
            }) else {
                return Ok(Some(member_run_contract));
            };
            combined_fill_run_contract
        };
        let member_index = usize::from(self.member_count);
        if member_index >= self.member_run_contracts.len() {
            return Ok(Some(member_run_contract));
        }
        self.combined_fill_run_contract = Some(combined_fill_run_contract);
        self.member_run_contracts[member_index] = Some(member_run_contract);
        self.member_count = self
            .member_count
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine prepared static dense bulk fill accumulator member count overflowed"))?;
        Ok(None)
    }

    const fn is_empty(&self) -> bool {
        self.member_count == 0
    }

    const fn should_fuse(&self) -> bool {
        self.member_count > 1
    }

    const fn combined_fill_run_contract(&self) -> Option<&GbaMachineArm7tdmiPreparedStaticBulkFillRunContract> {
        self.combined_fill_run_contract.as_ref()
    }

    fn member_run_contract(
        &self,
        member_index: usize,
    ) -> Option<&GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract> {
        if member_index >= usize::from(self.member_count) {
            return None;
        }
        self.member_run_contracts
            .get(member_index)
            .and_then(Option::as_ref)
    }

    fn clear(&mut self) {
        self.combined_fill_run_contract = None;
        self.member_count = 0;
    }
}

#[derive(Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanCopyRunAccumulator {
    combined_copy_run_contract: Option<GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract>,
    member_run_contracts:
        [Option<GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract>; GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT_USIZE],
    member_count: u16,
}

impl GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanCopyRunAccumulator {
    fn try_record_next(
        &mut self,
        member_run_contract: GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract>, DolrusError> {
        let combined_copy_run_contract = {
            let Some(copy_run_contract) = member_run_contract.copy_run_contract() else {
                return Ok(Some(member_run_contract));
            };
            let Some(combined_copy_run_contract) = (match self.combined_copy_run_contract {
                Some(combined_copy_run_contract) => combined_copy_run_contract.try_append_copy(*copy_run_contract),
                None => Some(*copy_run_contract),
            }) else {
                return Ok(Some(member_run_contract));
            };
            combined_copy_run_contract
        };
        let member_index = usize::from(self.member_count);
        if member_index >= self.member_run_contracts.len() {
            return Ok(Some(member_run_contract));
        }
        self.combined_copy_run_contract = Some(combined_copy_run_contract);
        self.member_run_contracts[member_index] = Some(member_run_contract);
        self.member_count = self
            .member_count
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine prepared static dense bulk copy accumulator member count overflowed"))?;
        Ok(None)
    }

    const fn is_empty(&self) -> bool {
        self.member_count == 0
    }

    const fn should_fuse(&self) -> bool {
        self.member_count > 1
    }

    const fn combined_copy_run_contract(&self) -> Option<&GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract> {
        self.combined_copy_run_contract.as_ref()
    }

    fn member_run_contract(
        &self,
        member_index: usize,
    ) -> Option<&GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract> {
        if member_index >= usize::from(self.member_count) {
            return None;
        }
        self.member_run_contracts
            .get(member_index)
            .and_then(Option::as_ref)
    }

    fn clear(&mut self) {
        self.combined_copy_run_contract = None;
        self.member_count = 0;
    }
}

struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember {
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    op_count: u16,
    remaining_cycle_budget: u32,
}

struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor<'span> {
    span: &'span GbaMachineArm7tdmiPreparedExecutionBlockSpan,
    block_count: u16,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    handle_offset: u16,
    block_op_offset: u16,
    span_run_facts: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts,
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts {
    fn has_executed(&self) -> bool {
        self.total_executed_instruction_count != 0
    }

    fn remaining_cycle_budget(
        &self,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<u32> {
        runtime_window_lease
            .cycle_budget()
            .checked_sub(self.total_cycle_count)
            .filter(|remaining_cycle_budget| *remaining_cycle_budget != 0)
    }

    fn record_executed_member(
        &mut self,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> Result<u32, DolrusError> {
        let run_cycle_count = prepared_run_step.cycle_count();
        if run_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared static execution block span member",
            ));
        }

        let member_preceding_cycle_count = self.total_cycle_count;
        self.total_cycle_count = self
            .total_cycle_count
            .checked_add(run_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine prepared static execution block span cycle count overflowed"))?;
        self.total_executed_instruction_count = self
            .total_executed_instruction_count
            .checked_add(prepared_run_step.executed_instruction_count())
            .ok_or_else(|| DolrusError::new("gba machine prepared static execution block span instruction count overflowed"))?;
        self.executed_block_count = self
            .executed_block_count
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("gba machine prepared static execution block span block count overflowed"))?;
        self.requires_runtime_flush_after_read = prepared_run_step.requires_runtime_flush_after_read();
        self.requires_post_instruction_dma_service = prepared_run_step.requires_post_instruction_dma_service();
        if let Some(member_audio_mmio_replay_step) = prepared_run_step.audio_mmio_replay_step() {
            self.audio_mmio_replay_step = Some(
                member_audio_mmio_replay_step
                    .with_preceding_cycle_count_offset(member_preceding_cycle_count)
                    .ok_or_else(|| DolrusError::new("gba machine prepared static execution block span audio MMIO replay cycle offset overflowed"))?,
            );
        }

        Ok(run_cycle_count)
    }

    fn should_stop_after_member(
        &self,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
        member_op_count: u16,
    ) -> bool {
        self.requires_runtime_flush_after_read
            || self.requires_post_instruction_dma_service
            || prepared_run_step.executed_instruction_count() != member_op_count as u32
    }

    fn record_trusted_static_exit_after_member(
        &mut self,
        member_run: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun,
        member_op_count: u16,
    ) {
        self.trusted_static_exit = if member_run.prepared_run_step.executed_instruction_count() == member_op_count as u32 {
            member_run.trusted_static_exit
        } else {
            None
        };
    }

    fn record_performance_counters(
        &self,
        machine: &mut GbaMachine,
    ) {
        machine
            .arm7tdmi_performance_counters
            .record_prepared_static_execution_block_span_run(self.executed_block_count, self.total_executed_instruction_count);
    }

    fn into_run_step(self) -> GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunStep {
        let trusted_static_exit = self.trusted_static_exit;
        let active_block_tail_run_step = if self.requires_runtime_flush_after_read {
            if let Some(audio_mmio_replay_step) = self.audio_mmio_replay_step {
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_audio_mmio_replay_runtime_flush(
                    self.total_cycle_count,
                    self.total_executed_instruction_count,
                    None,
                    audio_mmio_replay_step,
                )
            } else if self.requires_post_instruction_dma_service {
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read_and_post_instruction_dma_service(
                    self.total_cycle_count,
                    self.total_executed_instruction_count,
                    None,
                )
            } else {
                GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_runtime_flush_after_read(self.total_cycle_count, self.total_executed_instruction_count, None)
            }
        } else if self.requires_post_instruction_dma_service {
            GbaMachineArm7tdmiActiveBlockTailRunStep::new_with_post_instruction_dma_service(self.total_cycle_count, self.total_executed_instruction_count, None)
        } else {
            GbaMachineArm7tdmiActiveBlockTailRunStep::new(self.total_cycle_count, self.total_executed_instruction_count, None)
        };

        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunStep::new(active_block_tail_run_step, trusted_static_exit)
    }
}

fn record_prepared_static_execution_block_span_member_run_facts(
    machine: &mut GbaMachine,
    span_run_facts: &mut GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts,
    member_run: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun,
    op_count: u16,
) -> Result<bool, DolrusError> {
    let run_cycle_count = span_run_facts.record_executed_member(&member_run.prepared_run_step)?;
    span_run_facts.record_trusted_static_exit_after_member(member_run, op_count);
    if member_run
        .prepared_run_step
        .suppresses_prepared_static_entry_after_run()
    {
        machine.record_prepared_static_entry_runtime_reject_until_suppressed_with_source_for_entry_contract(
            &member_run.entry_contract,
            RUNTIME_BOUNDARY_FLUSH_SUPPRESSION_SOURCE,
        );
    } else {
        machine.record_prepared_static_entry_runtime_success_for_entry_contract(&member_run.entry_contract, run_cycle_count);
    }
    Ok(span_run_facts.should_stop_after_member(&member_run.prepared_run_step, op_count))
}

impl<'span> GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor<'span> {
    fn new(span_run_contract: &'span GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract) -> Self {
        Self {
            span: span_run_contract.span(),
            block_count: span_run_contract.span_descriptor().block_count(),
            runtime_window_lease: *span_run_contract.runtime_window_lease(),
            handle_offset: 0,
            block_op_offset: 0,
            span_run_facts: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts::default(),
        }
    }

    fn has_executed(&self) -> bool {
        self.span_run_facts.has_executed()
    }

    fn next_member(
        &mut self,
        machine: &GbaMachine,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember> {
        if self.handle_offset >= self.block_count {
            return None;
        }
        let span_member = self.span.member_at_offset(self.handle_offset);
        if span_member.is_dummy() || span_member.block_op_offset() != self.block_op_offset {
            return None;
        }
        let op_count = span_member.op_count();
        if op_count == 0 {
            return None;
        }
        let remaining_cycle_budget = self
            .span_run_facts
            .remaining_cycle_budget(self.runtime_window_lease)?;
        if self.has_executed() {
            if super::prepared_static_min_cycle_budget_for_span_member_within_cycle_budget(machine, span_member, remaining_cycle_budget).is_none() {
                self.span_run_facts
                    .record_trusted_successor_source(self.span, self.handle_offset);
                return None;
            }
        }
        Some(GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember {
            span_member,
            op_count,
            remaining_cycle_budget,
        })
    }

    fn record_member_run(
        &mut self,
        machine: &mut GbaMachine,
        member_run: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun,
        op_count: u16,
    ) -> Result<bool, DolrusError> {
        if record_prepared_static_execution_block_span_member_run_facts(machine, &mut self.span_run_facts, &member_run, op_count)? {
            return Ok(true);
        }
        let Some(next_handle_offset) = self.handle_offset.checked_add(1) else {
            return Ok(true);
        };
        let Some(next_block_op_offset) = self.block_op_offset.checked_add(op_count) else {
            return Ok(true);
        };
        self.handle_offset = next_handle_offset;
        self.block_op_offset = next_block_op_offset;
        Ok(false)
    }

    fn record_already_advanced_member_run(
        &mut self,
        machine: &mut GbaMachine,
        member_run: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun,
        op_count: u16,
    ) -> Result<bool, DolrusError> {
        record_prepared_static_execution_block_span_member_run_facts(machine, &mut self.span_run_facts, &member_run, op_count)
    }

    fn advance_after_accumulated_member(
        &mut self,
        op_count: u16,
    ) -> Result<bool, DolrusError> {
        let Some(next_handle_offset) = self.handle_offset.checked_add(1) else {
            return Ok(true);
        };
        let Some(next_block_op_offset) = self.block_op_offset.checked_add(op_count) else {
            return Ok(true);
        };
        self.handle_offset = next_handle_offset;
        self.block_op_offset = next_block_op_offset;
        Ok(false)
    }

    fn finish(self) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts> {
        if !self.span_run_facts.has_executed() {
            return None;
        }
        Some(self.span_run_facts)
    }
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts {
    fn record_trusted_successor_source(
        &mut self,
        span: &GbaMachineArm7tdmiPreparedExecutionBlockSpan,
        successor_offset: u16,
    ) {
        let Some(trusted_static_exit) = self.trusted_static_exit else {
            return;
        };
        let Some(successor_source) = prepared_static_source_for_span_member(span, successor_offset) else {
            return;
        };
        if successor_source.instruction_address() == trusted_static_exit.instruction_address()
            && successor_source.execution_mode() == trusted_static_exit.execution_mode()
        {
            self.trusted_static_exit = Some(trusted_static_exit.with_successor_source(successor_source));
        }
    }
}

fn prepared_static_source_for_span_member(
    span: &GbaMachineArm7tdmiPreparedExecutionBlockSpan,
    member_offset: u16,
) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
    let span_member = span.member_at_offset(member_offset);
    if span_member.is_dummy() {
        return None;
    }
    let successor_offset = member_offset.checked_add(1)?;
    let successor_member = if successor_offset < span.count() {
        span.member_at_offset(successor_offset)
    } else {
        GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::default()
    };
    Some(GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new_with_span_head(
        span_member.instruction_address(),
        span_member.execution_mode(),
        span_member.execution_block_handle(),
        GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::new(span_member, successor_member),
    ))
}

#[cfg(test)]
pub(super) fn execute_prepared_static_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    Ok(
        execute_prepared_static_execution_block_span_run_with_entry_guard(machine, &span_run_contract, true)?
            .map(GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunStep::into_active_block_tail_run_step),
    )
}

#[cfg(test)]
pub(super) fn execute_prepared_static_execution_block_span_run_with_entry_source_guard(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    Ok(
        execute_prepared_static_execution_block_span_run_with_entry_guard(machine, &span_run_contract, true)?
            .map(GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunStep::into_active_block_tail_run_step),
    )
}

pub(super) fn execute_prepared_static_execution_block_span_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunStep>, DolrusError> {
    execute_prepared_static_execution_block_span_run_with_entry_guard(machine, span_run_contract, false)
}

pub(super) fn execute_prepared_static_single_execution_block_span_member_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunStep>, DolrusError> {
    if span_member.is_dummy() || span_member.block_op_offset() != 0 || !runtime_window_lease.has_cycle_budget() {
        return Ok(None);
    }

    let op_count = span_member.op_count();
    if op_count == 0 {
        return Ok(None);
    }

    let run_contract = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::trusted_single_member_run_contract(span_member, runtime_window_lease);
    let Some(prepared_run_step) = machine.execute_prepared_static_span_member_run_after_span_entry_guard(&run_contract)? else {
        return Ok(None);
    };
    let member_run = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
        entry_contract: *run_contract.entry_contract(),
        prepared_run_step,
        trusted_static_exit: trusted_static_exit_for_span_member(span_member),
    };
    let mut span_run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts::default();
    record_prepared_static_execution_block_span_member_run_facts(machine, &mut span_run_facts, &member_run, op_count)?;
    if !span_run_facts.has_executed() {
        return Ok(None);
    }
    span_run_facts.record_performance_counters(machine);
    Ok(Some(span_run_facts.into_run_step()))
}

pub(super) fn execute_prepared_static_direct_memory_single_execution_block_span_member_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunStep>, DolrusError> {
    let Some(run_contract) = GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract::from_singleton_span_member_after_entry_source_guard(
        span_member,
        runtime_window_lease,
    ) else {
        return Ok(None);
    };
    execute_prepared_static_direct_memory_single_execution_block_run_after_entry_source_guard(machine, run_contract)
}

fn execute_prepared_static_direct_memory_single_execution_block_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunStep>, DolrusError> {
    let Some(prepared_run_step) = machine.execute_prepared_static_direct_memory_entry_run(
        run_contract.entry_contract,
        run_contract.memory_effect_layout,
        run_contract.exit_contract,
        run_contract.prepared_direct_memory_payload_handle,
        run_contract.direct_memory_payload_route,
    )?
    else {
        return Ok(None);
    };
    let member_run = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
        entry_contract: run_contract.entry_contract,
        prepared_run_step,
        trusted_static_exit: run_contract.trusted_static_exit,
    };
    let mut span_run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts::default();
    record_prepared_static_execution_block_span_member_run_facts(machine, &mut span_run_facts, &member_run, run_contract.op_count)?;
    if !span_run_facts.has_executed() {
        return Ok(None);
    }
    span_run_facts.record_performance_counters(machine);
    Ok(Some(span_run_facts.into_run_step()))
}

pub(super) fn execute_prepared_static_terminal_pair_execution_block_span_member_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    first_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    terminal_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunStep>, DolrusError> {
    if first_member.is_dummy()
        || terminal_member.is_dummy()
        || first_member.block_op_offset() != 0
        || terminal_member.block_op_offset() != first_member.op_count()
        || !runtime_window_lease.has_cycle_budget()
    {
        return Ok(None);
    }

    let first_op_count = first_member.op_count();
    let terminal_op_count = terminal_member.op_count();
    if first_op_count == 0 || terminal_op_count == 0 {
        return Ok(None);
    }

    let first_run_contract =
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::trusted_single_member_run_contract(first_member, runtime_window_lease);
    let Some(first_prepared_run_step) = machine.execute_prepared_static_span_member_run_after_span_entry_guard(&first_run_contract)? else {
        return Ok(None);
    };
    let first_member_run = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
        entry_contract: *first_run_contract.entry_contract(),
        prepared_run_step: first_prepared_run_step,
        trusted_static_exit: trusted_static_exit_for_span_member(first_member),
    };

    let mut span_run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts::default();
    if record_prepared_static_execution_block_span_member_run_facts(machine, &mut span_run_facts, &first_member_run, first_op_count)? {
        span_run_facts.record_performance_counters(machine);
        return Ok(Some(span_run_facts.into_run_step()));
    }

    let Some(remaining_cycle_budget) = span_run_facts.remaining_cycle_budget(runtime_window_lease) else {
        span_run_facts.record_performance_counters(machine);
        return Ok(Some(span_run_facts.into_run_step()));
    };
    if super::prepared_static_min_cycle_budget_for_span_member_within_cycle_budget(machine, terminal_member, remaining_cycle_budget).is_none() {
        let trusted_static_exit = span_run_facts.trusted_static_exit;
        span_run_facts.trusted_static_exit = trusted_static_exit.map(|trusted_static_exit| {
            trusted_static_exit.with_successor_source(GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new_with_span_head(
                terminal_member.instruction_address(),
                terminal_member.execution_mode(),
                terminal_member.execution_block_handle(),
                GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::new(terminal_member, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::default()),
            ))
        });
        span_run_facts.record_performance_counters(machine);
        return Ok(Some(span_run_facts.into_run_step()));
    }

    let terminal_runtime_window_lease = runtime_window_lease.with_cycle_budget(remaining_cycle_budget);
    let terminal_run_contract =
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::trusted_single_member_run_contract(terminal_member, terminal_runtime_window_lease);
    let Some(terminal_prepared_run_step) = machine.execute_prepared_static_span_member_run_after_span_entry_guard(&terminal_run_contract)? else {
        span_run_facts.record_performance_counters(machine);
        return Ok(Some(span_run_facts.into_run_step()));
    };
    let terminal_member_run = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
        entry_contract: *terminal_run_contract.entry_contract(),
        prepared_run_step: terminal_prepared_run_step,
        trusted_static_exit: trusted_static_exit_for_span_member(terminal_member),
    };
    record_prepared_static_execution_block_span_member_run_facts(machine, &mut span_run_facts, &terminal_member_run, terminal_op_count)?;
    span_run_facts.record_performance_counters(machine);
    Ok(Some(span_run_facts.into_run_step()))
}

fn execute_prepared_static_execution_block_span_run_with_entry_guard(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
    validate_current_source: bool,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunStep>, DolrusError> {
    let span = span_run_contract.span();
    let span_descriptor = span_run_contract.span_descriptor();
    let runtime_window_lease = span_run_contract.runtime_window_lease();
    if span.is_empty() || span_descriptor.is_empty() || !runtime_window_lease.has_cycle_budget() {
        return Ok(None);
    }
    if validate_current_source && !span_run_contract.allows_span_entry(machine)? {
        return Ok(None);
    }
    if !validate_current_source && !span_run_contract.has_structural_span_entry() {
        return Ok(None);
    }

    let span_run_facts = if span.count() == 1 {
        execute_prepared_static_single_execution_block_span_run(machine, span_run_contract)?
    } else {
        match span_run_contract.backend_choice() {
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::Serial => {
                execute_prepared_static_serial_execution_block_span_run(machine, span_run_contract)?
            }
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::DenseMemorySerial => {
                execute_prepared_static_dense_memory_serial_execution_block_span_run(machine, span_run_contract)?
            }
        }
    };
    let Some(span_run_facts) = span_run_facts else {
        return Ok(None);
    };
    span_run_facts.record_performance_counters(machine);
    Ok(Some(span_run_facts.into_run_step()))
}

fn execute_prepared_static_single_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts>, DolrusError> {
    let span_member = span_run_contract.span().member_at_offset(0);
    if span_member.is_dummy() || span_member.block_op_offset() != 0 {
        return Ok(None);
    }

    let op_count = span_member.op_count();
    if op_count == 0 {
        return Ok(None);
    }

    let remaining_cycle_budget = span_run_contract.runtime_window_lease().cycle_budget();
    let Some(member_run) = execute_prepared_static_execution_block_span_member_run(machine, span_run_contract, span_member, remaining_cycle_budget)? else {
        return Ok(None);
    };

    let mut span_run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts::default();
    record_prepared_static_execution_block_span_member_run_facts(machine, &mut span_run_facts, &member_run, op_count)?;
    Ok(span_run_facts.has_executed().then_some(span_run_facts))
}

fn execute_prepared_static_dense_memory_serial_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts>, DolrusError> {
    let span_descriptor = span_run_contract.span_descriptor();
    if !span_descriptor.is_uniform_dense_memory_candidate() {
        return execute_prepared_static_serial_execution_block_span_run(machine, span_run_contract);
    }

    if let Some(span_run_facts) = execute_prepared_static_dense_bulk_memory_execution_block_span_member_runs(machine, span_run_contract)? {
        return Ok(Some(span_run_facts));
    }

    execute_prepared_static_serial_execution_block_span_run(machine, span_run_contract)
}

fn execute_prepared_static_serial_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts>, DolrusError> {
    execute_prepared_static_execution_block_span_member_runs(machine, span_run_contract)
}

fn execute_prepared_static_dense_bulk_memory_execution_block_span_member_runs(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts>, DolrusError> {
    let mut span_member_cursor = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor::new(span_run_contract);
    let mut fill_run_accumulator = GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanFillRunAccumulator::default();
    let mut copy_run_accumulator = GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanCopyRunAccumulator::default();
    while let Some(pending_member) = span_member_cursor.next_member(machine) {
        let Some(run_contract) = prepare_prepared_static_dense_bulk_memory_execution_block_span_member_run_contract(
            machine,
            span_run_contract,
            pending_member.span_member,
            pending_member.remaining_cycle_budget,
        )?
        else {
            if let Some(should_stop) =
                flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(machine, &mut span_member_cursor, &mut fill_run_accumulator)?
            {
                if should_stop {
                    break;
                }
            }
            if let Some(should_stop) =
                flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(machine, &mut span_member_cursor, &mut copy_run_accumulator)?
            {
                if should_stop {
                    break;
                }
            }
            if !span_member_cursor.has_executed() {
                return Ok(None);
            }
            break;
        };
        if run_contract.fill_run_contract().is_some() {
            if let Some(should_stop) =
                flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(machine, &mut span_member_cursor, &mut copy_run_accumulator)?
            {
                if should_stop {
                    break;
                }
            }
            if let Some(run_contract) = fill_run_accumulator.try_record_next(run_contract)? {
                let Some(should_stop) =
                    flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(machine, &mut span_member_cursor, &mut fill_run_accumulator)?
                else {
                    if !span_member_cursor.has_executed() {
                        return Ok(None);
                    }
                    break;
                };
                if should_stop {
                    break;
                }
                if fill_run_accumulator.try_record_next(run_contract)?.is_some() {
                    return Err(DolrusError::new(
                        "gba machine prepared static dense bulk fill accumulator rejected an empty fill run",
                    ));
                }
            }
            if span_member_cursor.advance_after_accumulated_member(pending_member.op_count)? {
                let Some(_) = flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(machine, &mut span_member_cursor, &mut fill_run_accumulator)?
                else {
                    if !span_member_cursor.has_executed() {
                        return Ok(None);
                    }
                    break;
                };
                break;
            }
            continue;
        }
        if run_contract.copy_run_contract().is_some() {
            if let Some(should_stop) =
                flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(machine, &mut span_member_cursor, &mut fill_run_accumulator)?
            {
                if should_stop {
                    break;
                }
            }
            if let Some(run_contract) = copy_run_accumulator.try_record_next(run_contract)? {
                let Some(should_stop) =
                    flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(machine, &mut span_member_cursor, &mut copy_run_accumulator)?
                else {
                    if !span_member_cursor.has_executed() {
                        return Ok(None);
                    }
                    break;
                };
                if should_stop {
                    break;
                }
                if copy_run_accumulator.try_record_next(run_contract)?.is_some() {
                    return Err(DolrusError::new(
                        "gba machine prepared static dense bulk copy accumulator rejected an empty copy run",
                    ));
                }
            }
            if span_member_cursor.advance_after_accumulated_member(pending_member.op_count)? {
                let Some(_) = flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(machine, &mut span_member_cursor, &mut copy_run_accumulator)?
                else {
                    if !span_member_cursor.has_executed() {
                        return Ok(None);
                    }
                    break;
                };
                break;
            }
            continue;
        }
        if let Some(should_stop) =
            flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(machine, &mut span_member_cursor, &mut fill_run_accumulator)?
        {
            if should_stop {
                break;
            }
        }
        if let Some(should_stop) =
            flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(machine, &mut span_member_cursor, &mut copy_run_accumulator)?
        {
            if should_stop {
                break;
            }
        }
        let Some(member_run) = execute_prepared_static_dense_bulk_memory_execution_block_span_member_run_contract(machine, &run_contract)? else {
            if !span_member_cursor.has_executed() {
                return Ok(None);
            }
            break;
        };
        if span_member_cursor.record_member_run(machine, member_run, pending_member.op_count)? {
            break;
        }
    }
    if let Some(should_stop) = flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(machine, &mut span_member_cursor, &mut fill_run_accumulator)? {
        if should_stop && !span_member_cursor.has_executed() {
            return Ok(None);
        }
    }
    if let Some(should_stop) = flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(machine, &mut span_member_cursor, &mut copy_run_accumulator)? {
        if should_stop && !span_member_cursor.has_executed() {
            return Ok(None);
        }
    }

    Ok(span_member_cursor.finish())
}

fn flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(
    machine: &mut GbaMachine,
    span_member_cursor: &mut GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor,
    fill_run_accumulator: &mut GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanFillRunAccumulator,
) -> Result<Option<bool>, DolrusError> {
    if fill_run_accumulator.is_empty() {
        return Ok(Some(false));
    }

    let Some(combined_fill_run_contract) = fill_run_accumulator.combined_fill_run_contract() else {
        return Err(DolrusError::new(
            "gba machine prepared static dense bulk fill accumulator had members without a combined fill",
        ));
    };

    let should_fuse = fill_run_accumulator.should_fuse();
    let member_run_cycle_counts = if should_fuse {
        let mut member_run_cycle_counts = [0u32; GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT_USIZE];
        let mut timing_cursor = machine.prepared_static_bulk_fill_timing_cursor_from_current_machine()?;
        for member_index in 0..usize::from(fill_run_accumulator.member_count) {
            let Some(member_run_contract) = fill_run_accumulator.member_run_contract(member_index) else {
                return Err(DolrusError::new(
                    "gba machine prepared static dense bulk fill accumulator missed a member contract",
                ));
            };
            let Some(fill_run_contract) = member_run_contract.fill_run_contract() else {
                return Err(DolrusError::new(
                    "gba machine prepared static dense bulk fill accumulator held a non-fill member",
                ));
            };
            let Some(timing_run) = machine.try_time_prepared_static_bulk_fill_execution_from_cursor(fill_run_contract, timing_cursor)? else {
                fill_run_accumulator.clear();
                return Ok(None);
            };
            timing_cursor = timing_run.timing_cursor();
            member_run_cycle_counts[member_index] = timing_run.run_cycle_count();
        }
        let combined_static_bulk_run_contract = GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract::Fill(*combined_fill_run_contract);
        let Some(_) = machine.try_execute_prepared_static_bulk_memory_run_contract(&combined_static_bulk_run_contract)? else {
            fill_run_accumulator.clear();
            return Ok(None);
        };
        Some(member_run_cycle_counts)
    } else {
        None
    };

    for member_index in 0..usize::from(fill_run_accumulator.member_count) {
        let Some(member_run_contract) = fill_run_accumulator.member_run_contract(member_index) else {
            return Err(DolrusError::new(
                "gba machine prepared static dense bulk fill accumulator missed a member contract",
            ));
        };
        let op_count = member_run_contract.span_member.op_count();
        let member_run = if let Some(member_run_cycle_counts) = member_run_cycle_counts.as_ref() {
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
                entry_contract: *member_run_contract.span_member_run_contract.entry_contract(),
                prepared_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    member_run_cycle_counts[member_index],
                    member_run_contract
                        .static_bulk_run_contract
                        .executed_instruction_count(),
                    None,
                ),
                trusted_static_exit: trusted_static_exit_for_span_member(member_run_contract.span_member),
            }
        } else {
            let Some(member_run) = execute_prepared_static_dense_bulk_memory_execution_block_span_member_run_contract(machine, member_run_contract)? else {
                fill_run_accumulator.clear();
                return Ok(None);
            };
            member_run
        };
        if span_member_cursor.record_already_advanced_member_run(machine, member_run, op_count)? {
            fill_run_accumulator.clear();
            return Ok(Some(true));
        }
    }
    fill_run_accumulator.clear();
    Ok(Some(false))
}

fn flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(
    machine: &mut GbaMachine,
    span_member_cursor: &mut GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor,
    copy_run_accumulator: &mut GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanCopyRunAccumulator,
) -> Result<Option<bool>, DolrusError> {
    if copy_run_accumulator.is_empty() {
        return Ok(Some(false));
    }

    let Some(combined_copy_run_contract) = copy_run_accumulator.combined_copy_run_contract() else {
        return Err(DolrusError::new(
            "gba machine prepared static dense bulk copy accumulator had members without a combined copy",
        ));
    };

    let should_fuse = copy_run_accumulator.should_fuse();
    let member_run_cycle_counts = if should_fuse {
        let mut member_run_cycle_counts = [0u32; GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT_USIZE];
        let mut timing_cursor = machine.prepared_static_bulk_fill_timing_cursor_from_current_machine()?;
        for member_index in 0..usize::from(copy_run_accumulator.member_count) {
            let Some(member_run_contract) = copy_run_accumulator.member_run_contract(member_index) else {
                return Err(DolrusError::new(
                    "gba machine prepared static dense bulk copy accumulator missed a member contract",
                ));
            };
            let Some(copy_run_contract) = member_run_contract.copy_run_contract() else {
                return Err(DolrusError::new(
                    "gba machine prepared static dense bulk copy accumulator held a non-copy member",
                ));
            };
            let Some(timing_run) = machine.try_time_prepared_static_bulk_copy_execution_from_cursor(copy_run_contract, timing_cursor)? else {
                copy_run_accumulator.clear();
                return Ok(None);
            };
            timing_cursor = timing_run.timing_cursor();
            member_run_cycle_counts[member_index] = timing_run.run_cycle_count();
        }
        let combined_static_bulk_run_contract = GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract::Copy(*combined_copy_run_contract);
        let Some(_) = machine.try_execute_prepared_static_bulk_memory_run_contract(&combined_static_bulk_run_contract)? else {
            copy_run_accumulator.clear();
            return Ok(None);
        };
        Some(member_run_cycle_counts)
    } else {
        None
    };

    for member_index in 0..usize::from(copy_run_accumulator.member_count) {
        let Some(member_run_contract) = copy_run_accumulator.member_run_contract(member_index) else {
            return Err(DolrusError::new(
                "gba machine prepared static dense bulk copy accumulator missed a member contract",
            ));
        };
        let op_count = member_run_contract.span_member.op_count();
        let member_run = if let Some(member_run_cycle_counts) = member_run_cycle_counts.as_ref() {
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
                entry_contract: *member_run_contract.span_member_run_contract.entry_contract(),
                prepared_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    member_run_cycle_counts[member_index],
                    member_run_contract
                        .static_bulk_run_contract
                        .executed_instruction_count(),
                    None,
                ),
                trusted_static_exit: trusted_static_exit_for_span_member(member_run_contract.span_member),
            }
        } else {
            let Some(member_run) = execute_prepared_static_dense_bulk_memory_execution_block_span_member_run_contract(machine, member_run_contract)? else {
                copy_run_accumulator.clear();
                return Ok(None);
            };
            member_run
        };
        if span_member_cursor.record_already_advanced_member_run(machine, member_run, op_count)? {
            copy_run_accumulator.clear();
            return Ok(Some(true));
        }
    }
    copy_run_accumulator.clear();
    Ok(Some(false))
}

fn execute_prepared_static_execution_block_span_member_runs(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunFacts>, DolrusError> {
    let mut span_member_cursor = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor::new(span_run_contract);
    while let Some(pending_member) = span_member_cursor.next_member(machine) {
        let Some(member_run) = execute_prepared_static_execution_block_span_member_run(
            machine,
            span_run_contract,
            pending_member.span_member,
            pending_member.remaining_cycle_budget,
        )?
        else {
            if !span_member_cursor.has_executed() {
                return Ok(None);
            }
            break;
        };
        if span_member_cursor.record_member_run(machine, member_run, pending_member.op_count)? {
            break;
        }
    }

    Ok(span_member_cursor.finish())
}

fn prepare_prepared_static_dense_bulk_memory_execution_block_span_member_run_contract(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    remaining_cycle_budget: u32,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract>, DolrusError> {
    let span_member_run_contract = span_run_contract.span_member_run_contract_after_span_entry_guard(span_member, remaining_cycle_budget);
    let Some(static_bulk_run_contract) = machine.try_prepare_prepared_static_bulk_memory_span_member_run_after_span_entry_guard(&span_member_run_contract)?
    else {
        return Ok(None);
    };
    Ok(Some(GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract {
        span_member,
        span_member_run_contract,
        static_bulk_run_contract,
    }))
}

fn execute_prepared_static_dense_bulk_memory_execution_block_span_member_run_contract(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticDenseBulkMemorySpanMemberRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun>, DolrusError> {
    let expected_instruction_count = run_contract
        .static_bulk_run_contract
        .executed_instruction_count();
    if expected_instruction_count != u32::from(run_contract.span_member.op_count()) {
        return Err(DolrusError::new(
            "gba machine dense prepared static span bulk contract did not cover the descriptor member",
        ));
    }
    let Some(prepared_run_step) = machine.try_execute_prepared_static_bulk_memory_run_contract(&run_contract.static_bulk_run_contract)? else {
        return Ok(None);
    };
    if prepared_run_step.executed_instruction_count() != expected_instruction_count {
        return Err(DolrusError::new(
            "gba machine dense prepared static span bulk execution did not cover the descriptor member",
        ));
    }
    Ok(Some(GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
        entry_contract: *run_contract.span_member_run_contract.entry_contract(),
        prepared_run_step,
        trusted_static_exit: trusted_static_exit_for_span_member(run_contract.span_member),
    }))
}

fn execute_prepared_static_execution_block_span_member_run(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    remaining_cycle_budget: u32,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun>, DolrusError> {
    let run_contract = span_run_contract.span_member_run_contract_after_span_entry_guard(span_member, remaining_cycle_budget);
    Ok(machine
        .execute_prepared_static_span_member_run_after_span_entry_guard(&run_contract)?
        .map(|prepared_run_step| GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun {
            entry_contract: *run_contract.entry_contract(),
            prepared_run_step,
            trusted_static_exit: trusted_static_exit_for_span_member(span_member),
        }))
}

fn trusted_static_exit_for_span_member(
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit> {
    if !span_member.allows_trusted_static_exit() {
        return None;
    }
    Some(GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit::new(
        span_member.static_exit_program_counter(),
        span_member.execution_mode(),
    ))
}
