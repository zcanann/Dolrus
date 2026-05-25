use common_errors::DolrusError;

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract;

use super::prepared_static_direct_memory_execution_block::{
    GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract,
    execute_prepared_static_direct_memory_single_execution_block_run_after_entry_source_guard,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;
use super::prepared_static_span_execution::execute_prepared_static_execution_block_span_run_after_entry_source_guard;

#[derive(Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedStaticForegroundExecutionBlockRunContract {
    DirectMemorySingleton(GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract),
    Span(GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract),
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
