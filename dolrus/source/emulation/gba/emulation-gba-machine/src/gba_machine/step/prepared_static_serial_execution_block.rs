use common_errors::DolrusError;

use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun, GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts,
};
use super::prepared_static_execution_block_span_member_cursor::GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor;
use super::prepared_static_execution_block_trusted_exit::trusted_static_exit_for_execution_block_span_member;
use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedExecutionBlockSpanMember;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract;

pub(super) fn execute_prepared_static_serial_execution_block_span_member_runs(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts>, DolrusError> {
    let mut span_member_cursor = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor::new(span_run_contract);
    while let Some(pending_member) = span_member_cursor.next_member(machine) {
        let Some(member_run) = execute_prepared_static_serial_execution_block_span_member_run(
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

pub(super) fn execute_prepared_static_serial_execution_block_span_member_run(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    remaining_cycle_budget: u32,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun>, DolrusError> {
    let run_contract = span_run_contract.span_member_run_contract_after_span_entry_guard(span_member, remaining_cycle_budget);
    Ok(machine
        .execute_prepared_static_span_member_run_after_span_entry_guard(&run_contract)?
        .map(|prepared_run_step| GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun {
            entry_contract: *run_contract.entry_contract(),
            prepared_run_step,
            trusted_static_exit: trusted_static_exit_for_execution_block_span_member(span_member),
        }))
}
