use common_errors::DolrusError;

use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun, GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts,
};
use super::prepared_static_execution_block_span_member_cursor::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember,
};
use super::prepared_static_execution_block_trusted_exit::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit, trusted_static_exit_for_execution_block_span_member,
};
use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedExecutionBlockSpanMember;
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract, GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticSerialExecutionBlockMemberRunContract {
    span_member_run_contract: GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
}

impl GbaMachineArm7tdmiPreparedStaticSerialExecutionBlockMemberRunContract {
    pub(super) fn from_trusted_single_member(
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        if span_member.is_dummy() || span_member.op_count() == 0 || !runtime_window_lease.has_cycle_budget() {
            return None;
        }
        Some(Self {
            span_member_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::trusted_single_member_run_contract(
                span_member,
                runtime_window_lease,
            ),
            trusted_static_exit: trusted_static_exit_for_execution_block_span_member(span_member),
        })
    }

    pub(super) fn from_span_member_after_span_entry_guard(
        span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        remaining_cycle_budget: u32,
    ) -> Option<Self> {
        if span_member.is_dummy() || span_member.op_count() == 0 {
            return None;
        }
        Some(Self {
            span_member_run_contract: span_run_contract.span_member_run_contract_after_span_entry_guard(span_member, remaining_cycle_budget),
            trusted_static_exit: trusted_static_exit_for_execution_block_span_member(span_member),
        })
    }

    pub(super) fn from_pending_member_after_span_entry_guard(pending_member: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember) -> Option<Self> {
        let span_member = pending_member.span_member();
        if span_member.is_dummy() || pending_member.op_count() == 0 {
            return None;
        }
        Some(Self {
            span_member_run_contract: pending_member.into_span_member_run_contract(),
            trusted_static_exit: trusted_static_exit_for_execution_block_span_member(span_member),
        })
    }

    fn member_run_with_step(
        &self,
        prepared_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun {
        GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun {
            entry_contract: *self.span_member_run_contract.entry_contract(),
            prepared_run_step,
            trusted_static_exit: self.trusted_static_exit,
        }
    }
}

pub(super) fn execute_prepared_static_serial_execution_block_span_member_runs(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts>, DolrusError> {
    let mut span_member_cursor = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor::new(span_run_contract);
    while let Some(pending_member) = span_member_cursor.next_member(machine) {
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

    Ok(span_member_cursor.finish())
}

fn execute_prepared_static_serial_execution_block_pending_member_run(
    machine: &mut GbaMachine,
    pending_member: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPendingMember,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun>, DolrusError> {
    let Some(run_contract) = GbaMachineArm7tdmiPreparedStaticSerialExecutionBlockMemberRunContract::from_pending_member_after_span_entry_guard(pending_member)
    else {
        return Ok(None);
    };
    execute_prepared_static_serial_execution_block_member_run_contract(machine, &run_contract)
}

pub(super) fn execute_prepared_static_serial_execution_block_member_run_contract(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticSerialExecutionBlockMemberRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun>, DolrusError> {
    Ok(machine
        .execute_prepared_static_span_member_run_after_span_entry_guard(&run_contract.span_member_run_contract)?
        .map(|prepared_run_step| run_contract.member_run_with_step(prepared_run_step)))
}
