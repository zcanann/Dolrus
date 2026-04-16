use common_errors::DolrusError;

use crate::{
    InterpreterStepBudget, InterpreterStopReason, PowerPcInterpreterExecutionCapture, PowerPcInterpreterRunOutcome, PowerPcMainRamReadCapture,
    PowerPcMainRamWriteCapture,
};

pub trait PowerPcCaptureMemoryAccess {
    fn set_instruction_step_index(
        &mut self,
        instruction_step_index: u64,
    );

    fn has_remaining_capture_capacity(&self) -> bool;

    fn finish(self) -> (Vec<PowerPcMainRamReadCapture>, Vec<PowerPcMainRamWriteCapture>);
}

pub fn execute_powerpc_instructions_with_capture<ExecutionState, MemoryAccess, ExecuteInstructions>(
    execution_state: &mut ExecutionState,
    maximum_instruction_count: u64,
    mut memory_access: MemoryAccess,
    execute_instructions: ExecuteInstructions,
) -> Result<PowerPcInterpreterExecutionCapture, DolrusError>
where
    MemoryAccess: PowerPcCaptureMemoryAccess,
    ExecuteInstructions: Fn(&mut ExecutionState, InterpreterStepBudget, &mut MemoryAccess) -> Result<PowerPcInterpreterRunOutcome, DolrusError>,
{
    let mut executed_instruction_count = 0;
    let mut final_stop_reason = InterpreterStopReason::BudgetExhausted;

    while executed_instruction_count < maximum_instruction_count && memory_access.has_remaining_capture_capacity() {
        memory_access.set_instruction_step_index(executed_instruction_count);
        let step_outcome = execute_instructions(execution_state, InterpreterStepBudget::new(1), &mut memory_access)?;
        executed_instruction_count += step_outcome.executed_instruction_count();
        final_stop_reason = step_outcome.stop_reason();

        if step_outcome.executed_instruction_count() == 0 || step_outcome.stop_reason() != InterpreterStopReason::BudgetExhausted {
            let (main_ram_read_captures, main_ram_write_captures) = memory_access.finish();
            return Ok(PowerPcInterpreterExecutionCapture::new(
                PowerPcInterpreterRunOutcome::new(executed_instruction_count, final_stop_reason),
                main_ram_read_captures,
                main_ram_write_captures,
            ));
        }
    }

    let remaining_instruction_count = maximum_instruction_count.saturating_sub(executed_instruction_count);
    if remaining_instruction_count > 0 {
        let remaining_outcome = execute_instructions(execution_state, InterpreterStepBudget::new(remaining_instruction_count), &mut memory_access)?;
        executed_instruction_count += remaining_outcome.executed_instruction_count();
        final_stop_reason = remaining_outcome.stop_reason();
    }

    let (main_ram_read_captures, main_ram_write_captures) = memory_access.finish();
    Ok(PowerPcInterpreterExecutionCapture::new(
        PowerPcInterpreterRunOutcome::new(executed_instruction_count, final_stop_reason),
        main_ram_read_captures,
        main_ram_write_captures,
    ))
}
