use common_errors::DolrusError;

use super::GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT;
use super::prepared_static_dense_bulk_memory_execution_block::execute_prepared_static_dense_bulk_memory_execution_block_span_member_runs;
use super::prepared_static_execution_block_run_facts::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts;
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;
use super::prepared_static_serial_execution_block::execute_prepared_static_serial_execution_block_span_member_runs;
use crate::gba_machine::GbaMachine;
#[cfg(test)]
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedExecutionBlockSpan;
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use common_types::ArenaHandle;

use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload,
};
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanExecutionRoute, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
};

pub(super) fn prepared_static_execution_block_span_for_source(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
    machine.static_prepared_execution_block_span_for_head(prepared_static_source.span_head(), GBA_ARM7TDMI_PREPARED_STATIC_EXECUTION_BLOCK_SPAN_MAX_COUNT)
}

#[cfg(test)]
pub(super) fn prepared_static_execution_block_span_run_contract_for_span(
    machine: &GbaMachine,
    span: GbaMachineArm7tdmiPreparedExecutionBlockSpan,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract> {
    prepared_static_execution_block_span_payload_for_span(machine, span)?.run_contract(runtime_window_lease)
}

pub(super) fn prepared_static_execution_block_span_run_contract_for_source_after_entry_source_guard(
    machine: &mut GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract> {
    let payload = prepared_static_execution_block_cached_span_payload_for_source_after_entry_source_guard(machine, prepared_static_source).or_else(|| {
        let payload = prepared_static_execution_block_span_payload_for_source(machine, prepared_static_source)?;
        record_prepared_static_execution_block_span_payload_for_source_after_entry_source_guard(machine, prepared_static_source, payload)
    })?;
    payload.run_contract(runtime_window_lease)
}

pub(super) fn prepared_static_execution_block_cached_span_payload_for_source_after_entry_source_guard(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload> {
    let payload_handle = machine.prepared_static_span_execution_block_payload_handle_for_source(prepared_static_source);
    let cached_payload = machine.prepared_static_span_execution_block_payload_ref_for_handle(payload_handle);
    if !cached_payload.is_dummy() {
        return Some(*cached_payload);
    }
    None
}

pub(super) fn record_prepared_static_execution_block_span_payload_for_source_after_entry_source_guard(
    machine: &mut GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    payload: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload> {
    let payload_handle = machine.record_prepared_static_span_execution_block_payload_for_source(prepared_static_source, payload);
    let payload = machine.prepared_static_span_execution_block_payload_ref_for_handle(payload_handle);
    (!payload.is_dummy()).then_some(*payload)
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

fn prepared_static_execution_block_span_payload_for_span(
    machine: &GbaMachine,
    span: GbaMachineArm7tdmiPreparedExecutionBlockSpan,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload> {
    let payload = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload::new(
        span,
        prepared_static_execution_block_successor_source_after_span_completion(machine, &span),
    );
    (!payload.is_dummy()).then_some(payload)
}

pub(super) fn prepared_static_execution_block_span_payload_for_source(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload> {
    prepared_static_execution_block_span_payload_for_span(machine, prepared_static_execution_block_span_for_source(machine, prepared_static_source))
}

impl GbaMachine {
    pub(in crate::gba_machine) fn reset_prepared_static_span_execution_block_payloads(&mut self) {
        self.arm7tdmi_prepared_static_span_execution_block_payload_arena
            .reset();
    }

    fn prepared_static_span_execution_block_payload_handle_for_source(
        &self,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    ) -> ArenaHandle {
        self.prepared_static_span_execution_payload_handle_for_execution_block_handle(entry_source.execution_block_handle())
    }

    fn prepared_static_span_execution_block_payload_ref_for_handle(
        &self,
        payload_handle: ArenaHandle,
    ) -> &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload {
        self.arm7tdmi_prepared_static_span_execution_block_payload_arena
            .get(payload_handle)
    }

    fn record_prepared_static_span_execution_block_payload_for_source(
        &mut self,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        payload: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload,
    ) -> ArenaHandle {
        if payload.is_dummy() {
            return ArenaHandle::dummy();
        }
        let payload_handle = self
            .arm7tdmi_prepared_static_span_execution_block_payload_arena
            .insert(payload);
        self.record_static_prepared_span_execution_payload_handle(entry_source.execution_block_handle(), payload_handle);
        payload_handle
    }
}

#[cfg(test)]
pub(super) fn prepared_static_execution_block_span_run_contract_for_source(
    machine: &GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract> {
    let span = prepared_static_execution_block_span_for_source(machine, prepared_static_source);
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
    if !span_run_contract.is_runnable() || !span_run_contract.allows_span_entry(machine)? {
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
    if !span_run_contract.is_runnable() {
        return Ok(None);
    }

    execute_prepared_static_execution_block_span_run_after_validated_entry(machine, span_run_contract)
}

fn execute_prepared_static_execution_block_span_run_after_validated_entry(
    machine: &mut GbaMachine,
    span_run_contract: &GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let span_run_facts = match span_run_contract.execution_route() {
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanExecutionRoute::Serial => {
            execute_prepared_static_serial_execution_block_span_run(machine, span_run_contract)?
        }
        GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanExecutionRoute::DenseMemorySerial => {
            execute_prepared_static_dense_memory_serial_execution_block_span_run(machine, span_run_contract)?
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
