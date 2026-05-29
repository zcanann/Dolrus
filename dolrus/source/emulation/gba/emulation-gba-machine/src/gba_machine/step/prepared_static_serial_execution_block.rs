use common_errors::DolrusError;

use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun,
};
use super::prepared_static_execution_block_span_member_cursor::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember,
};
use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract;

pub(super) fn execute_prepared_static_serial_execution_block_span_member_runs(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts>, DolrusError> {
    let mut span_member_cursor = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor::new(machine, span_run_contract);
    while let Some(pending_member) = span_member_cursor.next_member(machine)? {
        let pending_op_count = pending_member.op_count();
        let Some(member_run) = execute_prepared_static_serial_execution_block_pending_member_run(machine, pending_member)? else {
            if !span_member_cursor.has_executed() {
                return Ok(None);
            }
            break;
        };
        if span_member_cursor.record_member_run(machine, member_run, pending_op_count)? {
            break;
        }
    }

    Ok(span_member_cursor.finish(machine))
}

fn execute_prepared_static_serial_execution_block_pending_member_run(
    machine: &mut GbaMachine,
    pending_member: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun>, DolrusError> {
    let run_contract = pending_member.into_span_member_run_contract();
    Ok(machine
        .execute_prepared_static_span_member_run_after_span_entry_guard(&run_contract)?
        .map(|prepared_run_step| {
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberRun::new(
                *run_contract.entry_contract(),
                prepared_run_step,
                run_contract.trusted_static_exit(),
            )
        }))
}
