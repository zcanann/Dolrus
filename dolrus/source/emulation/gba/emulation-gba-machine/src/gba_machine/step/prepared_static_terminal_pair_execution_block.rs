use common_errors::DolrusError;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::{GbaMachineArm7tdmiPreparedExecutionBlockSpanHead, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember};
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;

use super::prepared_static_cycle_budget::prepared_static_min_cycle_budget_for_span_member_within_cycle_budget;
use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts, record_prepared_static_execution_block_member_run_facts,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;
use super::prepared_static_serial_execution_block::{
    GbaMachineArm7tdmiPreparedStaticSerialExecutionBlockMemberRunContract, execute_prepared_static_serial_execution_block_member_run_contract,
};

pub(super) fn execute_prepared_static_terminal_pair_execution_block_span_member_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    first_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    terminal_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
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

    let Some(first_run_contract) =
        GbaMachineArm7tdmiPreparedStaticSerialExecutionBlockMemberRunContract::from_trusted_single_member(first_member, runtime_window_lease)
    else {
        return Ok(None);
    };
    let Some(first_member_run) = execute_prepared_static_serial_execution_block_member_run_contract(machine, &first_run_contract)? else {
        return Ok(None);
    };

    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    if record_prepared_static_execution_block_member_run_facts(machine, &mut run_facts, &first_member_run, first_op_count)? {
        run_facts.record_performance_counters(machine);
        return Ok(Some(run_facts.into_run_step()));
    }

    let Some(remaining_cycle_budget) = run_facts.remaining_cycle_budget(runtime_window_lease) else {
        run_facts.record_performance_counters(machine);
        return Ok(Some(run_facts.into_run_step()));
    };
    if prepared_static_min_cycle_budget_for_span_member_within_cycle_budget(machine, terminal_member, remaining_cycle_budget).is_none() {
        run_facts.record_explicit_trusted_successor_source(GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new_with_span_head(
            terminal_member.instruction_address(),
            terminal_member.execution_mode(),
            terminal_member.execution_block_handle(),
            GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::new(terminal_member, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::default()),
        ));
        run_facts.record_performance_counters(machine);
        return Ok(Some(run_facts.into_run_step()));
    }

    let terminal_runtime_window_lease = runtime_window_lease.with_cycle_budget(remaining_cycle_budget);
    let Some(terminal_run_contract) =
        GbaMachineArm7tdmiPreparedStaticSerialExecutionBlockMemberRunContract::from_trusted_single_member(terminal_member, terminal_runtime_window_lease)
    else {
        run_facts.record_performance_counters(machine);
        return Ok(Some(run_facts.into_run_step()));
    };
    let Some(terminal_member_run) = execute_prepared_static_serial_execution_block_member_run_contract(machine, &terminal_run_contract)? else {
        run_facts.record_performance_counters(machine);
        return Ok(Some(run_facts.into_run_step()));
    };
    record_prepared_static_execution_block_member_run_facts(machine, &mut run_facts, &terminal_member_run, terminal_op_count)?;
    run_facts.record_performance_counters(machine);
    Ok(Some(run_facts.into_run_step()))
}
