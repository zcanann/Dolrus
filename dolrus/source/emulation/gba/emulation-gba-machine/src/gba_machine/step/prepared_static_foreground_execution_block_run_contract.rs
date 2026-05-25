use common_errors::DolrusError;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedExecutionBlockSpanHead, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
};
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract;

use super::prepared_static_direct_memory_execution_block::{
    GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract,
    execute_prepared_static_direct_memory_single_execution_block_run_after_entry_source_guard,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;
use super::prepared_static_span_execution::{
    execute_prepared_static_execution_block_span_run_after_entry_source_guard, prepared_static_execution_block_span_for_head,
    prepared_static_execution_block_span_run_contract_for_span,
};

#[derive(Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract {
    DirectMemorySingleton(GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract),
    Span(GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract),
}

impl GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract {
    pub(super) fn from_span_head_after_entry_source_guard(
        machine: &GbaMachine,
        span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
        entry_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        prepared_static_span_for_run: Option<GbaMachineArm7tdmiPreparedExecutionBlockSpan>,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        if !span_head.can_extend_span()
            && let Some(direct_memory_run_contract) =
                GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract::from_singleton_span_member_after_entry_source_guard(
                    entry_member,
                    runtime_window_lease,
                )
        {
            return Some(Self::DirectMemorySingleton(direct_memory_run_contract));
        }

        let prepared_static_span = prepared_static_span_for_run.unwrap_or_else(|| prepared_static_execution_block_span_for_head(machine, span_head));
        prepared_static_execution_block_span_run_contract_for_span(machine, prepared_static_span, runtime_window_lease).map(Self::Span)
    }
}

pub(super) fn execute_prepared_static_foreground_execution_block_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    match run_contract {
        GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::DirectMemorySingleton(direct_memory_run_contract) => {
            execute_prepared_static_direct_memory_single_execution_block_run_after_entry_source_guard(machine, direct_memory_run_contract)
        }
        GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract::Span(span_run_contract) => {
            execute_prepared_static_execution_block_span_run_after_entry_source_guard(machine, span_run_contract)
        }
    }
}
