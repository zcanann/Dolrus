use common_errors::DolrusError;

use super::GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT;
use super::prepared_static_dense_bulk_memory_execution_block::execute_prepared_static_dense_bulk_memory_execution_block_span_member_runs;
use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockMemberRun, GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts,
    record_prepared_static_execution_block_member_run_facts,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;
use super::prepared_static_execution_block_span_member_cursor::GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor;
use super::prepared_static_execution_block_trusted_exit::trusted_static_exit_for_execution_block_span_member;
use crate::gba_machine::GbaMachine;
#[cfg(test)]
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use crate::gba_machine::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedExecutionBlockSpanHead, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
};
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
#[cfg(test)]
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
};

#[cfg(test)]
pub(super) fn prepared_static_execution_block_span_head_for_source(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanHead {
    machine.static_prepared_execution_block_span_head_for_source(prepared_static_source)
}

pub(super) fn prepared_static_execution_block_span_for_head(
    machine: &GbaMachine,
    span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
    machine.static_prepared_execution_block_span_for_head(span_head, GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT)
}

pub(super) fn prepared_static_execution_block_span_run_contract_for_span(
    span: GbaMachineArm7tdmiPreparedExecutionBlockSpan,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract> {
    if !runtime_window_lease.has_cycle_budget() || span.first_handle().is_dummy() || span.is_empty() {
        return None;
    }
    let span_run_contract = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::new(span, runtime_window_lease);
    if span_run_contract.span_descriptor().is_empty() {
        return None;
    }
    Some(span_run_contract)
}

#[cfg(test)]
pub(super) fn prepared_static_execution_block_span_run_contract_for_source(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract> {
    let span_head = prepared_static_execution_block_span_head_for_source(machine, prepared_static_source);
    let span = prepared_static_execution_block_span_for_head(machine, span_head);
    prepared_static_execution_block_span_run_contract_for_span(span, runtime_window_lease)
}

#[cfg(test)]
pub(super) fn execute_prepared_static_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    Ok(
        execute_prepared_static_execution_block_span_run_with_entry_guard(machine, &span_run_contract, true)?
            .map(GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep::into_active_block_tail_run_step),
    )
}

#[cfg(test)]
pub(super) fn execute_prepared_static_execution_block_span_run_with_entry_source_guard(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    Ok(
        execute_prepared_static_execution_block_span_run_with_entry_guard(machine, &span_run_contract, true)?
            .map(GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep::into_active_block_tail_run_step),
    )
}

pub(super) fn execute_prepared_static_execution_block_span_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    execute_prepared_static_execution_block_span_run_with_entry_guard(machine, span_run_contract, false)
}

fn execute_prepared_static_execution_block_span_run_with_entry_guard(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
    validate_current_source: bool,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let span = span_run_contract.span();
    let span_descriptor = span_run_contract.span_descriptor();
    let runtime_window_lease = span_run_contract.runtime_window_lease();
    if span.is_empty() || span_descriptor.is_empty() || !runtime_window_lease.has_cycle_budget() {
        return Ok(None);
    }
    if validate_current_source && !span_run_contract.allows_span_entry(machine)? {
        return Ok(None);
    }
    if !validate_current_source && !span_run_contract.has_structural_span_entry() {
        return Ok(None);
    }

    let span_run_facts = if span.count() == 1 {
        execute_prepared_static_single_execution_block_span_run(machine, span_run_contract)?
    } else {
        match span_run_contract.backend_choice() {
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::Serial => {
                execute_prepared_static_serial_execution_block_span_run(machine, span_run_contract)?
            }
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::DenseMemorySerial => {
                execute_prepared_static_dense_memory_serial_execution_block_span_run(machine, span_run_contract)?
            }
        }
    };
    let Some(span_run_facts) = span_run_facts else {
        return Ok(None);
    };
    span_run_facts.record_performance_counters(machine);
    Ok(Some(span_run_facts.into_run_step()))
}

fn execute_prepared_static_single_execution_block_span_run(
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
    let Some(member_run) = execute_prepared_static_execution_block_span_member_run(machine, span_run_contract, span_member, remaining_cycle_budget)? else {
        return Ok(None);
    };

    let mut span_run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    record_prepared_static_execution_block_member_run_facts(machine, &mut span_run_facts, &member_run, op_count)?;
    Ok(span_run_facts.has_executed().then_some(span_run_facts))
}

fn execute_prepared_static_dense_memory_serial_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts>, DolrusError> {
    let span_descriptor = span_run_contract.span_descriptor();
    if !span_descriptor.is_uniform_dense_memory_candidate() {
        return execute_prepared_static_serial_execution_block_span_run(machine, span_run_contract);
    }

    if let Some(span_run_facts) = execute_prepared_static_dense_bulk_memory_execution_block_span_member_runs(machine, span_run_contract)? {
        return Ok(Some(span_run_facts));
    }

    execute_prepared_static_serial_execution_block_span_run(machine, span_run_contract)
}

fn execute_prepared_static_serial_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts>, DolrusError> {
    execute_prepared_static_execution_block_span_member_runs(machine, span_run_contract)
}

fn execute_prepared_static_execution_block_span_member_runs(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts>, DolrusError> {
    let mut span_member_cursor = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanMemberCursor::new(span_run_contract);
    while let Some(pending_member) = span_member_cursor.next_member(machine) {
        let Some(member_run) = execute_prepared_static_execution_block_span_member_run(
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

fn execute_prepared_static_execution_block_span_member_run(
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
