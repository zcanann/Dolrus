use common_errors::DolrusError;

use super::GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT;
use super::prepared_static_execution_block_run_facts::GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun;
use super::prepared_static_execution_block_trusted_exit::trusted_static_exit_for_execution_block_span_member;
use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedExecutionBlockSpanMember;
use crate::gba_machine::arm7tdmi_prepared_bulk_execution::{
    GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract, GbaMachineArm7tdmiPreparedStaticBulkFillRunContract,
    GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract,
};
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract, GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
};

const GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT_USIZE: usize = GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT as usize;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract {
    pub(super) span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    pub(super) span_member_run_contract: GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    pub(super) static_bulk_run_contract: GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract,
}

impl GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract {
    pub(super) fn fill_run_contract(&self) -> Option<&GbaMachineArm7tdmiPreparedStaticBulkFillRunContract> {
        self.static_bulk_run_contract.as_fill()
    }

    pub(super) fn copy_run_contract(&self) -> Option<&GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract> {
        self.static_bulk_run_contract.as_copy()
    }
}

#[derive(Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockFillRunAccumulator {
    combined_fill_run_contract: Option<GbaMachineArm7tdmiPreparedStaticBulkFillRunContract>,
    member_run_contracts: [Option<GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract>;
        GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT_USIZE],
    pub(super) member_count: u16,
}

impl GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockFillRunAccumulator {
    pub(super) fn try_record_next(
        &mut self,
        member_run_contract: GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract>, DolrusError> {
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

    pub(super) const fn is_empty(&self) -> bool {
        self.member_count == 0
    }

    pub(super) const fn should_fuse(&self) -> bool {
        self.member_count > 1
    }

    pub(super) const fn combined_fill_run_contract(&self) -> Option<&GbaMachineArm7tdmiPreparedStaticBulkFillRunContract> {
        self.combined_fill_run_contract.as_ref()
    }

    pub(super) fn member_run_contract(
        &self,
        member_index: usize,
    ) -> Option<&GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract> {
        if member_index >= usize::from(self.member_count) {
            return None;
        }
        self.member_run_contracts
            .get(member_index)
            .and_then(Option::as_ref)
    }

    pub(super) fn clear(&mut self) {
        self.combined_fill_run_contract = None;
        self.member_count = 0;
    }
}

#[derive(Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockCopyRunAccumulator {
    combined_copy_run_contract: Option<GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract>,
    member_run_contracts: [Option<GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract>;
        GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT_USIZE],
    pub(super) member_count: u16,
}

impl GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockCopyRunAccumulator {
    pub(super) fn try_record_next(
        &mut self,
        member_run_contract: GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract>, DolrusError> {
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

    pub(super) const fn is_empty(&self) -> bool {
        self.member_count == 0
    }

    pub(super) const fn should_fuse(&self) -> bool {
        self.member_count > 1
    }

    pub(super) const fn combined_copy_run_contract(&self) -> Option<&GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract> {
        self.combined_copy_run_contract.as_ref()
    }

    pub(super) fn member_run_contract(
        &self,
        member_index: usize,
    ) -> Option<&GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract> {
        if member_index >= usize::from(self.member_count) {
            return None;
        }
        self.member_run_contracts
            .get(member_index)
            .and_then(Option::as_ref)
    }

    pub(super) fn clear(&mut self) {
        self.combined_copy_run_contract = None;
        self.member_count = 0;
    }
}

pub(super) fn prepare_prepared_static_dense_bulk_memory_execution_block_member_run_contract(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    remaining_cycle_budget: u32,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract>, DolrusError> {
    let span_member_run_contract = span_run_contract.span_member_run_contract_after_span_entry_guard(span_member, remaining_cycle_budget);
    let Some(static_bulk_run_contract) = machine.try_prepare_prepared_static_bulk_memory_span_member_run_after_span_entry_guard(&span_member_run_contract)?
    else {
        return Ok(None);
    };
    Ok(Some(GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract {
        span_member,
        span_member_run_contract,
        static_bulk_run_contract,
    }))
}

pub(super) fn execute_prepared_static_dense_bulk_memory_execution_block_member_run_contract(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun>, DolrusError> {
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
    Ok(Some(GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun {
        entry_contract: *run_contract.span_member_run_contract.entry_contract(),
        prepared_run_step,
        trusted_static_exit: trusted_static_exit_for_execution_block_span_member(run_contract.span_member),
    }))
}
