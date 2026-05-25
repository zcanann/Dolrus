use common_errors::DolrusError;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedExecutionBlockSpanMember;
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;

use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts, record_prepared_static_execution_block_member_run_facts,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;
use super::prepared_static_serial_execution_block::{
    GbaMachineArm7tdmiPreparedStaticSerialExecutionBlockMemberRunContract, execute_prepared_static_serial_execution_block_member_run_contract,
};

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

    let Some(run_contract) =
        GbaMachineArm7tdmiPreparedStaticSerialExecutionBlockMemberRunContract::from_trusted_single_member(span_member, runtime_window_lease)
    else {
        return Ok(None);
    };
    let Some(member_run) = execute_prepared_static_serial_execution_block_member_run_contract(machine, &run_contract)? else {
        return Ok(None);
    };
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    record_prepared_static_execution_block_member_run_facts(machine, &mut run_facts, &member_run, op_count)?;
    if !run_facts.has_executed() {
        return Ok(None);
    }
    run_facts.record_performance_counters(machine);
    Ok(Some(run_facts.into_run_step()))
}
