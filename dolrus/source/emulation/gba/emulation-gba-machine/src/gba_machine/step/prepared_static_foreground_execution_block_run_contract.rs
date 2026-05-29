use common_errors::DolrusError;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute;
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload,
    GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
};

use super::prepared_static_block_memory_execution_block::{
    GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract, execute_prepared_static_block_memory_execution_block_run_after_entry_source_guard,
};
use super::prepared_static_control_execution_block::{
    GbaMachineArm7tdmiPreparedStaticControlExecutionBlockRunContract, execute_prepared_static_control_execution_block_run_after_entry_source_guard,
};
use super::prepared_static_direct_memory_execution_block::{
    GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract, execute_prepared_static_direct_memory_execution_block_run_after_entry_source_guard,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;
use super::prepared_static_register_execution_block::{
    GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockRunContract, execute_prepared_static_register_execution_block_run_after_entry_source_guard,
};
use super::prepared_static_span_execution::{
    execute_prepared_static_execution_block_span_run_after_entry_source_guard,
    prepared_static_execution_block_cached_span_payload_for_source_after_entry_source_guard,
    prepared_static_execution_block_span_run_contract_for_source_after_entry_source_guard,
};

#[derive(Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract {
    RegisterEntry(GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockRunContract),
    DirectMemoryEntry(GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract),
    BlockMemoryEntry(GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract),
    ControlEntry(GbaMachineArm7tdmiPreparedStaticControlExecutionBlockRunContract),
    Span(GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract),
}

impl GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract {
    pub(super) fn from_prepared_static_source_after_entry_source_guard(
        machine: &mut GbaMachine,
        prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        prepared_static_span_payload_for_run: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload>,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        let entry_member = prepared_static_source.entry_member();
        if entry_member.is_dummy() || !runtime_window_lease.has_cycle_budget() {
            return None;
        }

        match entry_member.foreground_entry_route() {
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::DirectMemoryEntry => {
                GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract::from_entry_source_after_entry_source_guard(
                    machine,
                    prepared_static_source,
                    runtime_window_lease,
                )
                .map(Self::DirectMemoryEntry)
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::BlockMemoryEntry => {
                GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract::from_entry_source_after_entry_source_guard(
                    machine,
                    prepared_static_source,
                    runtime_window_lease,
                )
                .map(Self::BlockMemoryEntry)
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::Span => {
                if let Some(prepared_static_span_payload) = prepared_static_span_payload_for_run {
                    return prepared_static_span_payload
                        .run_contract(runtime_window_lease)
                        .map(Self::Span);
                }
                prepared_static_execution_block_span_run_contract_for_source_after_entry_source_guard(machine, prepared_static_source, runtime_window_lease)
                    .map(Self::Span)
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::ControlEntry => {
                GbaMachineArm7tdmiPreparedStaticControlExecutionBlockRunContract::from_entry_source_after_entry_source_guard(
                    machine,
                    prepared_static_source,
                    runtime_window_lease,
                )
                .map(Self::ControlEntry)
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::RegisterOrSpan => {
                let prepared_static_span_payload_for_run = prepared_static_span_payload_for_run
                    .or_else(|| prepared_static_execution_block_cached_span_payload_for_source_after_entry_source_guard(machine, prepared_static_source));
                if prepared_static_source.can_extend_span()
                    && prepared_static_span_payload_for_run
                        .as_ref()
                        .is_none_or(|payload| !payload.is_register_only())
                {
                    return prepared_static_span_payload_for_run
                        .and_then(|prepared_static_span_payload| prepared_static_span_payload.run_contract(runtime_window_lease))
                        .map(Self::Span);
                }

                if prepared_static_span_payload_for_run
                    .as_ref()
                    .map_or(true, |payload| payload.is_register_only())
                {
                    return GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockRunContract::from_entry_source_after_entry_source_guard(
                        machine,
                        prepared_static_source,
                        runtime_window_lease,
                    )
                    .map(Self::RegisterEntry);
                }

                if let Some(prepared_static_span_payload) = prepared_static_span_payload_for_run {
                    return prepared_static_span_payload
                        .run_contract(runtime_window_lease)
                        .map(Self::Span);
                }
                prepared_static_execution_block_span_run_contract_for_source_after_entry_source_guard(machine, prepared_static_source, runtime_window_lease)
                    .map(Self::Span)
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::None => None,
        }
    }
}

pub(super) fn execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    match run_contract {
        GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::RegisterEntry(register_run_contract) => {
            execute_prepared_static_register_execution_block_run_after_entry_source_guard(machine, register_run_contract)
        }
        GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::DirectMemoryEntry(direct_memory_run_contract) => {
            execute_prepared_static_direct_memory_execution_block_run_after_entry_source_guard(machine, direct_memory_run_contract)
        }
        GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::BlockMemoryEntry(block_memory_run_contract) => {
            execute_prepared_static_block_memory_execution_block_run_after_entry_source_guard(machine, block_memory_run_contract)
        }
        GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::ControlEntry(control_run_contract) => {
            execute_prepared_static_control_execution_block_run_after_entry_source_guard(machine, control_run_contract)
        }
        GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::Span(span_run_contract) => {
            execute_prepared_static_execution_block_span_run_after_entry_source_guard(machine, span_run_contract)
        }
    }
}
