use common_errors::DolrusError;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::{GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedMemoryEntryKind};
use crate::gba_machine::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionBackendKind;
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

fn prepared_static_span_is_register_only(span: &GbaMachineArm7tdmiPreparedExecutionBlockSpan) -> bool {
    if span.is_empty() || span.count() == 0 {
        return false;
    }
    let mut member_index = 0_u16;
    while member_index < span.count() {
        let span_member = span.member_at_offset(member_index);
        if span_member.is_dummy() || span_member.backend_kind() != GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly {
            return false;
        }
        member_index = member_index.saturating_add(1);
    }
    true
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

        match entry_member.memory_entry_kind() {
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory => {
                GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract::from_entry_source_after_entry_source_guard(
                    machine,
                    prepared_static_source,
                    runtime_window_lease,
                )
                .map(Self::DirectMemoryEntry)
            }
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory => {
                GbaMachineArm7tdmiPreparedStaticBlockMemoryExecutionBlockRunContract::from_entry_source_after_entry_source_guard(
                    machine,
                    prepared_static_source,
                    runtime_window_lease,
                )
                .map(Self::BlockMemoryEntry)
            }
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory => {
                if let Some(prepared_static_span_payload) = prepared_static_span_payload_for_run {
                    return prepared_static_span_payload
                        .run_contract(runtime_window_lease)
                        .map(Self::Span);
                }
                prepared_static_execution_block_span_run_contract_for_source_after_entry_source_guard(machine, prepared_static_source, runtime_window_lease)
                    .map(Self::Span)
            }
            GbaMachineArm7tdmiPreparedMemoryEntryKind::None => {
                if entry_member.backend_kind() == GbaMachineArm7tdmiPreparedExecutionBackendKind::Control {
                    return GbaMachineArm7tdmiPreparedStaticControlExecutionBlockRunContract::from_entry_source_after_entry_source_guard(
                        machine,
                        prepared_static_source,
                        runtime_window_lease,
                    )
                    .map(Self::ControlEntry);
                }
                if prepared_static_span_payload_for_run
                    .as_ref()
                    .map_or(true, |payload| prepared_static_span_is_register_only(payload.span()))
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
