use common_errors::DolrusError;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedExecutionBlockSpanMember;
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract;

use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun, GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts,
    record_prepared_static_execution_block_member_run_facts,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;
use super::prepared_static_execution_block_trusted_exit::trusted_static_exit_for_execution_block_span_member;
use super::prepared_static_serial_execution_block::execute_prepared_static_serial_execution_block_span_member_run;

pub(super) fn execute_prepared_static_single_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts>, DolrusError> {
    let span_member = span_run_contract.span().member_at_offset(0);
    if span_member.is_dummy() || span_member.block_op_offset() != 0 {
        return Ok(None);
    }

    let op_count = span_member.op_count();
    if op_count == 0 {
        return Ok(None);
    }

    let remaining_cycle_budget = span_run_contract.runtime_window_lease().cycle_budget();
    let Some(member_run) = execute_prepared_static_serial_execution_block_span_member_run(machine, span_run_contract, span_member, remaining_cycle_budget)?
    else {
        return Ok(None);
    };

    let mut span_run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    record_prepared_static_execution_block_member_run_facts(machine, &mut span_run_facts, &member_run, op_count)?;
    Ok(span_run_facts.has_executed().then_some(span_run_facts))
}

pub(super) fn execute_prepared_static_single_execution_block_span_member_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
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
    let member_run = GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun {
        entry_contract: *run_contract.entry_contract(),
        prepared_run_step,
        trusted_static_exit: trusted_static_exit_for_execution_block_span_member(span_member),
    };
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    record_prepared_static_execution_block_member_run_facts(machine, &mut run_facts, &member_run, op_count)?;
    if !run_facts.has_executed() {
        return Ok(None);
    }
    run_facts.record_performance_counters(machine);
    Ok(Some(run_facts.into_run_step()))
}
