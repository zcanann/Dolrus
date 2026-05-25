use common_errors::DolrusError;

use super::GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT;
use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun, GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts,
};
use super::prepared_static_execution_block_span_member_cursor::GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor;
use super::prepared_static_execution_block_trusted_exit::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit, trusted_static_exit_for_execution_block_span_member,
};
use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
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
    pub(super) op_count: u16,
    pub(super) span_member_run_contract: GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    pub(super) static_bulk_run_contract: GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract,
    pub(super) trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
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
    let op_count = span_member.op_count();
    let span_member_run_contract = span_run_contract.span_member_run_contract_after_span_entry_guard(span_member, remaining_cycle_budget);
    let Some(static_bulk_run_contract) = machine.try_prepare_prepared_static_bulk_memory_span_member_run_after_span_entry_guard(&span_member_run_contract)?
    else {
        return Ok(None);
    };
    Ok(Some(GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract {
        op_count,
        span_member_run_contract,
        static_bulk_run_contract,
        trusted_static_exit: trusted_static_exit_for_execution_block_span_member(span_member),
    }))
}

pub(super) fn execute_prepared_static_dense_bulk_memory_execution_block_member_run_contract(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockMemberRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun>, DolrusError> {
    let expected_instruction_count = run_contract
        .static_bulk_run_contract
        .executed_instruction_count();
    if expected_instruction_count != u32::from(run_contract.op_count) {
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
        trusted_static_exit: run_contract.trusted_static_exit,
    }))
}

pub(super) fn execute_prepared_static_dense_bulk_memory_execution_block_span_member_runs(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts>, DolrusError> {
    let mut span_member_cursor = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor::new(span_run_contract);
    let mut fill_run_accumulator = GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockFillRunAccumulator::default();
    let mut copy_run_accumulator = GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockCopyRunAccumulator::default();
    while let Some(pending_member) = span_member_cursor.next_member(machine) {
        let Some(run_contract) = prepare_prepared_static_dense_bulk_memory_execution_block_member_run_contract(
            machine,
            span_run_contract,
            pending_member.span_member,
            pending_member.remaining_cycle_budget,
        )?
        else {
            if let Some(should_stop) =
                flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(machine, &mut span_member_cursor, &mut fill_run_accumulator)?
            {
                if should_stop {
                    break;
                }
            }
            if let Some(should_stop) =
                flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(machine, &mut span_member_cursor, &mut copy_run_accumulator)?
            {
                if should_stop {
                    break;
                }
            }
            if !span_member_cursor.has_executed() {
                return Ok(None);
            }
            break;
        };
        if run_contract.fill_run_contract().is_some() {
            if let Some(should_stop) =
                flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(machine, &mut span_member_cursor, &mut copy_run_accumulator)?
            {
                if should_stop {
                    break;
                }
            }
            if let Some(run_contract) = fill_run_accumulator.try_record_next(run_contract)? {
                let Some(should_stop) =
                    flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(machine, &mut span_member_cursor, &mut fill_run_accumulator)?
                else {
                    if !span_member_cursor.has_executed() {
                        return Ok(None);
                    }
                    break;
                };
                if should_stop {
                    break;
                }
                if fill_run_accumulator.try_record_next(run_contract)?.is_some() {
                    return Err(DolrusError::new(
                        "gba machine prepared static dense bulk fill accumulator rejected an empty fill run",
                    ));
                }
            }
            if span_member_cursor.advance_after_accumulated_member(pending_member.op_count)? {
                let Some(_) = flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(machine, &mut span_member_cursor, &mut fill_run_accumulator)?
                else {
                    if !span_member_cursor.has_executed() {
                        return Ok(None);
                    }
                    break;
                };
                break;
            }
            continue;
        }
        if run_contract.copy_run_contract().is_some() {
            if let Some(should_stop) =
                flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(machine, &mut span_member_cursor, &mut fill_run_accumulator)?
            {
                if should_stop {
                    break;
                }
            }
            if let Some(run_contract) = copy_run_accumulator.try_record_next(run_contract)? {
                let Some(should_stop) =
                    flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(machine, &mut span_member_cursor, &mut copy_run_accumulator)?
                else {
                    if !span_member_cursor.has_executed() {
                        return Ok(None);
                    }
                    break;
                };
                if should_stop {
                    break;
                }
                if copy_run_accumulator.try_record_next(run_contract)?.is_some() {
                    return Err(DolrusError::new(
                        "gba machine prepared static dense bulk copy accumulator rejected an empty copy run",
                    ));
                }
            }
            if span_member_cursor.advance_after_accumulated_member(pending_member.op_count)? {
                let Some(_) = flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(machine, &mut span_member_cursor, &mut copy_run_accumulator)?
                else {
                    if !span_member_cursor.has_executed() {
                        return Ok(None);
                    }
                    break;
                };
                break;
            }
            continue;
        }
        if let Some(should_stop) =
            flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(machine, &mut span_member_cursor, &mut fill_run_accumulator)?
        {
            if should_stop {
                break;
            }
        }
        if let Some(should_stop) =
            flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(machine, &mut span_member_cursor, &mut copy_run_accumulator)?
        {
            if should_stop {
                break;
            }
        }
        let Some(member_run) = execute_prepared_static_dense_bulk_memory_execution_block_member_run_contract(machine, &run_contract)? else {
            if !span_member_cursor.has_executed() {
                return Ok(None);
            }
            break;
        };
        if span_member_cursor.record_member_run(machine, member_run, pending_member.op_count)? {
            break;
        }
    }
    if let Some(should_stop) = flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(machine, &mut span_member_cursor, &mut fill_run_accumulator)? {
        if should_stop && !span_member_cursor.has_executed() {
            return Ok(None);
        }
    }
    if let Some(should_stop) = flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(machine, &mut span_member_cursor, &mut copy_run_accumulator)? {
        if should_stop && !span_member_cursor.has_executed() {
            return Ok(None);
        }
    }

    Ok(span_member_cursor.finish())
}

fn flush_prepared_static_dense_bulk_memory_span_fill_run_accumulator(
    machine: &mut GbaMachine,
    span_member_cursor: &mut GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor,
    fill_run_accumulator: &mut GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockFillRunAccumulator,
) -> Result<Option<bool>, DolrusError> {
    if fill_run_accumulator.is_empty() {
        return Ok(Some(false));
    }

    let Some(combined_fill_run_contract) = fill_run_accumulator.combined_fill_run_contract() else {
        return Err(DolrusError::new(
            "gba machine prepared static dense bulk fill accumulator had members without a combined fill",
        ));
    };

    let should_fuse = fill_run_accumulator.should_fuse();
    let member_run_cycle_counts = if should_fuse {
        let mut member_run_cycle_counts = [0u32; GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT_USIZE];
        let mut timing_cursor = machine.prepared_static_bulk_fill_timing_cursor_from_current_machine()?;
        for member_index in 0..usize::from(fill_run_accumulator.member_count) {
            let Some(member_run_contract) = fill_run_accumulator.member_run_contract(member_index) else {
                return Err(DolrusError::new(
                    "gba machine prepared static dense bulk fill accumulator missed a member contract",
                ));
            };
            let Some(fill_run_contract) = member_run_contract.fill_run_contract() else {
                return Err(DolrusError::new(
                    "gba machine prepared static dense bulk fill accumulator held a non-fill member",
                ));
            };
            let Some(timing_run) = machine.try_time_prepared_static_bulk_fill_execution_from_cursor(fill_run_contract, timing_cursor)? else {
                fill_run_accumulator.clear();
                return Ok(None);
            };
            timing_cursor = timing_run.timing_cursor();
            member_run_cycle_counts[member_index] = timing_run.run_cycle_count();
        }
        let combined_static_bulk_run_contract = GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract::Fill(*combined_fill_run_contract);
        let Some(_) = machine.try_execute_prepared_static_bulk_memory_run_contract(&combined_static_bulk_run_contract)? else {
            fill_run_accumulator.clear();
            return Ok(None);
        };
        Some(member_run_cycle_counts)
    } else {
        None
    };

    for member_index in 0..usize::from(fill_run_accumulator.member_count) {
        let Some(member_run_contract) = fill_run_accumulator.member_run_contract(member_index) else {
            return Err(DolrusError::new(
                "gba machine prepared static dense bulk fill accumulator missed a member contract",
            ));
        };
        let op_count = member_run_contract.op_count;
        let member_run = if let Some(member_run_cycle_counts) = member_run_cycle_counts.as_ref() {
            GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun {
                entry_contract: *member_run_contract.span_member_run_contract.entry_contract(),
                prepared_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    member_run_cycle_counts[member_index],
                    member_run_contract
                        .static_bulk_run_contract
                        .executed_instruction_count(),
                    None,
                ),
                trusted_static_exit: member_run_contract.trusted_static_exit,
            }
        } else {
            let Some(member_run) = execute_prepared_static_dense_bulk_memory_execution_block_member_run_contract(machine, member_run_contract)? else {
                fill_run_accumulator.clear();
                return Ok(None);
            };
            member_run
        };
        if span_member_cursor.record_already_advanced_member_run(machine, member_run, op_count)? {
            fill_run_accumulator.clear();
            return Ok(Some(true));
        }
    }
    fill_run_accumulator.clear();
    Ok(Some(false))
}

fn flush_prepared_static_dense_bulk_memory_span_copy_run_accumulator(
    machine: &mut GbaMachine,
    span_member_cursor: &mut GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor,
    copy_run_accumulator: &mut GbaMachineArm7tdmiPreparedStaticDenseBulkMemoryExecutionBlockCopyRunAccumulator,
) -> Result<Option<bool>, DolrusError> {
    if copy_run_accumulator.is_empty() {
        return Ok(Some(false));
    }

    let Some(combined_copy_run_contract) = copy_run_accumulator.combined_copy_run_contract() else {
        return Err(DolrusError::new(
            "gba machine prepared static dense bulk copy accumulator had members without a combined copy",
        ));
    };

    let should_fuse = copy_run_accumulator.should_fuse();
    let member_run_cycle_counts = if should_fuse {
        let mut member_run_cycle_counts = [0u32; GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT_USIZE];
        let mut timing_cursor = machine.prepared_static_bulk_fill_timing_cursor_from_current_machine()?;
        for member_index in 0..usize::from(copy_run_accumulator.member_count) {
            let Some(member_run_contract) = copy_run_accumulator.member_run_contract(member_index) else {
                return Err(DolrusError::new(
                    "gba machine prepared static dense bulk copy accumulator missed a member contract",
                ));
            };
            let Some(copy_run_contract) = member_run_contract.copy_run_contract() else {
                return Err(DolrusError::new(
                    "gba machine prepared static dense bulk copy accumulator held a non-copy member",
                ));
            };
            let Some(timing_run) = machine.try_time_prepared_static_bulk_copy_execution_from_cursor(copy_run_contract, timing_cursor)? else {
                copy_run_accumulator.clear();
                return Ok(None);
            };
            timing_cursor = timing_run.timing_cursor();
            member_run_cycle_counts[member_index] = timing_run.run_cycle_count();
        }
        let combined_static_bulk_run_contract = GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract::Copy(*combined_copy_run_contract);
        let Some(_) = machine.try_execute_prepared_static_bulk_memory_run_contract(&combined_static_bulk_run_contract)? else {
            copy_run_accumulator.clear();
            return Ok(None);
        };
        Some(member_run_cycle_counts)
    } else {
        None
    };

    for member_index in 0..usize::from(copy_run_accumulator.member_count) {
        let Some(member_run_contract) = copy_run_accumulator.member_run_contract(member_index) else {
            return Err(DolrusError::new(
                "gba machine prepared static dense bulk copy accumulator missed a member contract",
            ));
        };
        let op_count = member_run_contract.op_count;
        let member_run = if let Some(member_run_cycle_counts) = member_run_cycle_counts.as_ref() {
            GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun {
                entry_contract: *member_run_contract.span_member_run_contract.entry_contract(),
                prepared_run_step: GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    member_run_cycle_counts[member_index],
                    member_run_contract
                        .static_bulk_run_contract
                        .executed_instruction_count(),
                    None,
                ),
                trusted_static_exit: member_run_contract.trusted_static_exit,
            }
        } else {
            let Some(member_run) = execute_prepared_static_dense_bulk_memory_execution_block_member_run_contract(machine, member_run_contract)? else {
                copy_run_accumulator.clear();
                return Ok(None);
            };
            member_run
        };
        if span_member_cursor.record_already_advanced_member_run(machine, member_run, op_count)? {
            copy_run_accumulator.clear();
            return Ok(Some(true));
        }
    }
    copy_run_accumulator.clear();
    Ok(Some(false))
}
