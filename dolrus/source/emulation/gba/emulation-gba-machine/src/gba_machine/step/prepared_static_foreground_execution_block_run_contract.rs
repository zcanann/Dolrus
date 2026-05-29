use common_errors::DolrusError;
use common_types::ArenaHandle;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute;
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract,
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
    prepared_static_execution_block_cached_span_payload_handle_for_source_after_entry_source_guard,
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
        machine: &GbaMachine,
        prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        prepared_static_span_payload_handle_for_run: ArenaHandle,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        let entry_member = prepared_static_source.entry_member();
        if entry_member.is_dummy() || !runtime_window_lease.has_cycle_budget() {
            return None;
        }

        match entry_member.foreground_entry_route() {
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::DirectMemoryEntry => {
                let execution_block_handle = prepared_static_source.execution_block_handle();
                let payload_handle = machine.prepared_static_direct_memory_execution_block_payload_handle_for_execution_block_handle(execution_block_handle);
                GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract::from_payload_handle(machine, payload_handle, runtime_window_lease)
                    .map(Self::DirectMemoryEntry)
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::BlockMemoryEntry => {
                let payload_handle = entry_member.prepared_block_memory_execution_payload_handle();
                GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract::from_payload_handle(machine, payload_handle, runtime_window_lease)
                    .map(Self::BlockMemoryEntry)
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::Span => {
                if !prepared_static_span_payload_handle_for_run.is_dummy() {
                    let run_contract = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::from_payload_handle(
                        prepared_static_span_payload_handle_for_run,
                        runtime_window_lease,
                    );
                    return run_contract
                        .is_runnable(machine)
                        .then_some(Self::Span(run_contract));
                }
                prepared_static_execution_block_span_run_contract_for_source_after_entry_source_guard(machine, prepared_static_source, runtime_window_lease)
                    .map(Self::Span)
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::ControlEntry => {
                let execution_block_handle = prepared_static_source.execution_block_handle();
                let payload_handle = machine.prepared_static_control_execution_block_payload_handle_for_execution_block_handle(execution_block_handle);
                GbaMachineArm7tdmiPreparedStaticControlExecutionBlockRunContract::from_payload_handle(machine, payload_handle, runtime_window_lease)
                    .map(Self::ControlEntry)
            }
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::RegisterOrSpan => {
                let prepared_static_span_payload_handle_for_run = if prepared_static_span_payload_handle_for_run.is_dummy() {
                    prepared_static_execution_block_cached_span_payload_handle_for_source_after_entry_source_guard(machine, prepared_static_source)
                } else {
                    prepared_static_span_payload_handle_for_run
                };
                let prepared_static_span_payload_for_run =
                    machine.prepared_static_span_execution_block_payload_ref_for_handle(prepared_static_span_payload_handle_for_run);
                if prepared_static_source.can_extend_span()
                    && (prepared_static_span_payload_for_run.is_dummy() || !prepared_static_span_payload_for_run.is_register_only())
                {
                    let run_contract = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::from_payload_handle(
                        prepared_static_span_payload_handle_for_run,
                        runtime_window_lease,
                    );
                    return run_contract
                        .is_runnable(machine)
                        .then_some(Self::Span(run_contract));
                }

                if prepared_static_span_payload_for_run.is_dummy() || prepared_static_span_payload_for_run.is_register_only() {
                    let payload_handle = entry_member.prepared_register_execution_payload_handle();
                    return GbaMachineArm7tdmiPreparedStaticRegisterExecutionBlockRunContract::from_payload_handle(
                        machine,
                        payload_handle,
                        runtime_window_lease,
                    )
                    .map(Self::RegisterEntry);
                }

                let run_contract = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::from_payload_handle(
                    prepared_static_span_payload_handle_for_run,
                    runtime_window_lease,
                );
                run_contract
                    .is_runnable(machine)
                    .then_some(Self::Span(run_contract))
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
