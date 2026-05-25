use common_errors::DolrusError;

use super::GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT;
use super::prepared_static_dense_bulk_memory_execution_block::execute_prepared_static_dense_bulk_memory_execution_block_span_member_runs;
use super::prepared_static_execution_block_run_facts::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts;
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;
use super::prepared_static_serial_execution_block::execute_prepared_static_serial_execution_block_span_member_runs;
use crate::gba_machine::GbaMachine;
#[cfg(test)]
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use crate::gba_machine::arm7tdmi_effect_block::{GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedExecutionBlockSpanHead};
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
};

pub(super) fn prepared_static_execution_block_span_for_head(
    machine: &GbaMachine,
    span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
    machine.static_prepared_execution_block_span_for_head(span_head, GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT)
}

pub(super) fn prepared_static_execution_block_span_run_contract_for_span(
    machine: &GbaMachine,
    span: GbaMachineArm7tdmiPreparedExecutionBlockSpan,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract> {
    if !runtime_window_lease.has_cycle_budget() || span.first_handle().is_dummy() || span.is_empty() {
        return None;
    }
    let successor_source_after_span_completion = prepared_static_execution_block_successor_source_after_span_completion(machine, &span);
    let span_run_contract = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::new(span, runtime_window_lease)
        .with_successor_source_after_span_completion(successor_source_after_span_completion);
    if span_run_contract.span_descriptor().is_empty() {
        return None;
    }
    Some(span_run_contract)
}

fn prepared_static_execution_block_successor_source_after_span_completion(
    machine: &GbaMachine,
    span: &GbaMachineArm7tdmiPreparedExecutionBlockSpan,
) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
    if span.count() == 0 {
        return None;
    }
    let previous_member_offset = span.count().checked_sub(1)?;
    let previous_member = span.member_at_offset(previous_member_offset);
    machine.static_prepared_execution_block_successor_source_for_member(previous_member)
}

#[cfg(test)]
pub(super) fn prepared_static_execution_block_span_run_contract_for_source(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract> {
    let span = prepared_static_execution_block_span_for_head(machine, prepared_static_source.span_head());
    prepared_static_execution_block_span_run_contract_for_span(machine, span, runtime_window_lease)
}

#[cfg(test)]
pub(super) fn execute_prepared_static_execution_block_span_run(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    execute_prepared_static_execution_block_span_run_with_entry_source_guard(machine, span_run_contract)
}

#[cfg(test)]
pub(super) fn execute_prepared_static_execution_block_span_run_with_entry_source_guard(
    machine: &mut GbaMachine,
    span_run_contract: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
    if !prepared_static_execution_block_span_run_contract_has_runnable_span(&span_run_contract) || !span_run_contract.allows_span_entry(machine)? {
        return Ok(None);
    }

    Ok(
        execute_prepared_static_execution_block_span_run_after_validated_entry(machine, &span_run_contract)?
            .map(GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep::into_active_block_tail_run_step),
    )
}

pub(super) fn execute_prepared_static_execution_block_span_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    if !prepared_static_execution_block_span_run_contract_has_runnable_span(span_run_contract) || !span_run_contract.has_structural_span_entry() {
        return Ok(None);
    }

    execute_prepared_static_execution_block_span_run_after_validated_entry(machine, span_run_contract)
}

fn prepared_static_execution_block_span_run_contract_has_runnable_span(
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract
) -> bool {
    let span = span_run_contract.span();
    let span_descriptor = span_run_contract.span_descriptor();
    let runtime_window_lease = span_run_contract.runtime_window_lease();
    !span.is_empty() && !span_descriptor.is_empty() && runtime_window_lease.has_cycle_budget()
}

fn execute_prepared_static_execution_block_span_run_after_validated_entry(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let span = span_run_contract.span();
    let span_run_facts = if span.count() == 1 {
        execute_prepared_static_serial_execution_block_span_run(machine, span_run_contract)?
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
    execute_prepared_static_serial_execution_block_span_member_runs(machine, span_run_contract)
}
