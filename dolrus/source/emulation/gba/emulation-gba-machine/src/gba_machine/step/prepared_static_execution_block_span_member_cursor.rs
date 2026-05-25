use common_errors::DolrusError;
use common_types::ArenaHandle;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedExecutionBlockSpanHead, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    GbaMachineArm7tdmiPreparedMemoryEntryKind,
};
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticEntryContract,
    GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract, GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
};
use crate::gba_machine::arm7tdmi_prepared_static_execution_block_trusted_exit::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit, trusted_static_exit_for_execution_block_span_member,
};

use super::prepared_static_cycle_budget::prepared_static_min_cycle_budget_for_span_member_within_cycle_budget;
use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun, GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts,
    record_prepared_static_execution_block_member_run_facts,
};

pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember {
    op_count: u16,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember {
    pub(super) const fn op_count(&self) -> u16 {
        self.op_count
    }

    pub(super) fn into_span_member_run_contract(self) -> GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract {
        GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract::new(self.span_member, self.entry_contract, self.runtime_window_lease)
    }

    pub(super) const fn entry_contract(&self) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        self.entry_contract
    }

    pub(super) const fn memory_entry_kind(&self) -> GbaMachineArm7tdmiPreparedMemoryEntryKind {
        self.span_member.memory_entry_kind()
    }

    pub(super) const fn prepared_bulk_memory_plan_handle(&self) -> ArenaHandle {
        self.span_member.prepared_bulk_memory_plan_handle()
    }

    pub(super) fn trusted_static_exit(&self) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit> {
        trusted_static_exit_for_execution_block_span_member(self.span_member)
    }
}

pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor<'span> {
    span_run_contract: &'span GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
    span: &'span GbaMachineArm7tdmiPreparedExecutionBlockSpan,
    block_count: u16,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    handle_offset: u16,
    block_op_offset: u16,
    span_run_facts: GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts,
}

impl<'span> GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor<'span> {
    pub(super) fn new(span_run_contract: &'span GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract) -> Self {
        Self {
            span_run_contract,
            span: span_run_contract.span(),
            block_count: span_run_contract.span_descriptor().block_count(),
            runtime_window_lease: *span_run_contract.runtime_window_lease(),
            handle_offset: 0,
            block_op_offset: 0,
            span_run_facts: GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default(),
        }
    }

    pub(super) fn has_executed(&self) -> bool {
        self.span_run_facts.has_executed()
    }

    pub(super) fn next_member(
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
        if self.has_executed() && prepared_static_min_cycle_budget_for_span_member_within_cycle_budget(machine, span_member, remaining_cycle_budget).is_none() {
            if let Some(successor_source) = prepared_static_source_for_execution_block_span_pending_member(self.span, self.handle_offset) {
                self.span_run_facts
                    .record_explicit_trusted_successor_source(successor_source);
            }
            return None;
        }
        let runtime_window_lease = self
            .runtime_window_lease
            .with_cycle_budget(remaining_cycle_budget);
        Some(GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember {
            op_count,
            span_member,
            entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract::trusted_span_member(span_member, runtime_window_lease),
            runtime_window_lease,
        })
    }

    pub(super) fn record_member_run(
        &mut self,
        machine: &mut GbaMachine,
        member_run: GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun,
        op_count: u16,
    ) -> Result<bool, DolrusError> {
        if record_prepared_static_execution_block_member_run_facts(machine, &mut self.span_run_facts, &member_run, op_count)? {
            return Ok(true);
        }
        self.advance_after_member(op_count)
    }

    pub(super) fn record_already_advanced_member_run(
        &mut self,
        machine: &mut GbaMachine,
        member_run: GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun,
        op_count: u16,
    ) -> Result<bool, DolrusError> {
        record_prepared_static_execution_block_member_run_facts(machine, &mut self.span_run_facts, &member_run, op_count)
    }

    pub(super) fn advance_after_accumulated_member(
        &mut self,
        op_count: u16,
    ) -> Result<bool, DolrusError> {
        self.advance_after_member(op_count)
    }

    pub(super) fn finish(self) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts> {
        let successor_source = self.successor_source_for_current_member_offset();
        self.finish_with_successor_source(successor_source)
    }

    fn finish_with_successor_source(
        mut self,
        successor_source: Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource>,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts> {
        if let Some(successor_source) = successor_source {
            self.span_run_facts
                .record_explicit_trusted_successor_source(successor_source);
        }
        self.span_run_facts
            .has_executed()
            .then_some(self.span_run_facts)
    }

    fn advance_after_member(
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

    fn successor_source_for_current_member_offset(&self) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
        if self.handle_offset < self.span.count() {
            return prepared_static_source_for_execution_block_span_pending_member(self.span, self.handle_offset);
        }
        if self.handle_offset != self.span.count() || self.span.count() == 0 {
            return None;
        }
        self.span_run_contract.successor_source_after_span_completion()
    }
}

fn prepared_static_source_for_execution_block_span_pending_member(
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
