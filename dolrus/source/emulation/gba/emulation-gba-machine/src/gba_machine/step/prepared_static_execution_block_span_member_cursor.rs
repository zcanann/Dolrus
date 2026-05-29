use common_errors::DolrusError;
use common_types::ArenaHandle;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedMemoryEntryKind;
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticEntryContract,
    GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract, GbaMachineArm7tdmiPreparedStaticSpanMemberPayload,
    GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
};
use crate::gba_machine::arm7tdmi_prepared_static_execution_block_trusted_exit::GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit;

use super::prepared_static_cycle_budget::prepared_static_refreshed_min_cycle_budget_for_span_member_within_cycle_budget;
use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun,
    record_prepared_static_execution_block_span_member_run_facts,
};

pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember {
    member_payload: GbaMachineArm7tdmiPreparedStaticSpanMemberPayload,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember {
    pub(super) const fn op_count(&self) -> u16 {
        self.member_payload.op_count()
    }

    pub(super) fn into_span_member_run_contract(self) -> GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract {
        GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract::new_with_trusted_static_exit(
            self.member_payload.span_member(),
            self.entry_contract,
            self.runtime_window_lease,
            self.member_payload.trusted_static_exit(),
        )
    }

    pub(super) const fn entry_contract(&self) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        self.entry_contract
    }

    pub(super) const fn memory_entry_kind(&self) -> GbaMachineArm7tdmiPreparedMemoryEntryKind {
        self.member_payload.memory_entry_kind()
    }

    pub(super) const fn prepared_bulk_memory_plan_handle(&self) -> ArenaHandle {
        self.member_payload.prepared_bulk_memory_plan_handle()
    }

    pub(super) const fn trusted_static_exit(&self) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit> {
        self.member_payload.trusted_static_exit()
    }
}

pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor<'span> {
    span_run_contract: &'span GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
    block_count: u16,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    handle_offset: u16,
    block_op_offset: u16,
    span_run_facts: GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts,
}

impl<'span> GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor<'span> {
    pub(super) fn new(
        machine: &GbaMachine,
        span_run_contract: &'span GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
    ) -> Self {
        Self {
            span_run_contract,
            block_count: span_run_contract.span_descriptor(machine).block_count(),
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
        machine: &mut GbaMachine,
    ) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember>, DolrusError> {
        if self.handle_offset >= self.block_count {
            return Ok(None);
        }
        let member_payload = self
            .span_run_contract
            .member_payload_at_offset(machine, self.handle_offset);
        let span_member = member_payload.span_member();
        if span_member.is_dummy() || span_member.block_op_offset() != self.block_op_offset {
            return Ok(None);
        }
        let op_count = member_payload.op_count();
        if op_count == 0 {
            return Ok(None);
        }
        let remaining_cycle_budget = self
            .span_run_facts
            .remaining_cycle_budget(self.runtime_window_lease);
        let Some(remaining_cycle_budget) = remaining_cycle_budget else {
            return Ok(None);
        };
        if self.has_executed()
            && prepared_static_refreshed_min_cycle_budget_for_span_member_within_cycle_budget(machine, span_member, remaining_cycle_budget)?.is_none()
        {
            if let Some(successor_source) = member_payload.successor_source_after_member() {
                self.span_run_facts
                    .record_explicit_trusted_successor_source(successor_source);
            }
            return Ok(None);
        }
        let runtime_window_lease = self
            .runtime_window_lease
            .with_cycle_budget(remaining_cycle_budget);
        Ok(Some(GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember {
            member_payload,
            entry_contract: member_payload.entry_contract_with_cycle_budget(remaining_cycle_budget),
            runtime_window_lease,
        }))
    }

    pub(super) fn record_member_run(
        &mut self,
        machine: &mut GbaMachine,
        member_run: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun,
        op_count: u16,
    ) -> Result<bool, DolrusError> {
        if record_prepared_static_execution_block_span_member_run_facts(machine, &mut self.span_run_facts, &member_run, op_count)? {
            return Ok(true);
        }
        self.advance_after_member(op_count)
    }

    pub(super) fn record_already_advanced_member_run(
        &mut self,
        machine: &mut GbaMachine,
        member_run: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun,
        op_count: u16,
    ) -> Result<bool, DolrusError> {
        record_prepared_static_execution_block_span_member_run_facts(machine, &mut self.span_run_facts, &member_run, op_count)
    }

    pub(super) fn advance_after_accumulated_member(
        &mut self,
        op_count: u16,
    ) -> Result<bool, DolrusError> {
        self.advance_after_member(op_count)
    }

    pub(super) fn finish(
        self,
        machine: &GbaMachine,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts> {
        let successor_source = self.successor_source_for_current_member_offset(machine);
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

    fn successor_source_for_current_member_offset(
        &self,
        machine: &GbaMachine,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
        if self.handle_offset < self.block_count {
            return self
                .span_run_contract
                .member_payload_at_offset(machine, self.handle_offset)
                .successor_source_after_member();
        }
        if self.handle_offset != self.block_count || self.block_count == 0 {
            return None;
        }
        self.span_run_contract
            .successor_source_after_span_completion(machine)
    }
}
