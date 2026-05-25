use common_errors::DolrusError;
use common_types::ArenaHandle;
use emulation_common_effect_graph_representations::{EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract};

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use crate::gba_machine::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember, GbaMachineArm7tdmiPreparedMemoryEntryKind,
};
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;

use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun, GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts,
    record_prepared_static_execution_block_member_run_facts,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;
use super::prepared_static_execution_block_trusted_exit::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit, trusted_static_exit_for_execution_block_span_member,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract {
    pub(super) entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    pub(super) memory_effect_layout: EffectGraphMemoryEffectLayout,
    pub(super) exit_contract: EffectGraphPreparedExitContract,
    pub(super) prepared_direct_memory_payload_handle: ArenaHandle,
    pub(super) direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
    pub(super) trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    pub(super) op_count: u16,
}

impl GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract {
    pub(super) fn from_singleton_span_member_after_entry_source_guard(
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
            trusted_static_exit: trusted_static_exit_for_execution_block_span_member(span_member),
            op_count,
        })
    }

    fn member_run_with_step(
        &self,
        prepared_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun {
        GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun {
            entry_contract: self.entry_contract,
            prepared_run_step,
            trusted_static_exit: self.trusted_static_exit,
        }
    }
}

pub(super) fn execute_prepared_static_direct_memory_single_execution_block_span_member_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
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
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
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
    let member_run = run_contract.member_run_with_step(prepared_run_step);
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    record_prepared_static_execution_block_member_run_facts(machine, &mut run_facts, &member_run, run_contract.op_count)?;
    if !run_facts.has_executed() {
        return Ok(None);
    }
    run_facts.record_performance_counters(machine);
    Ok(Some(run_facts.into_run_step()))
}
