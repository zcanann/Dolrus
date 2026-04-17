use common_errors::DolrusError;

pub trait PowerPcSynchronizationExecutionState {
    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    );
}

pub fn execute_synchronization_barrier<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcSynchronizationExecutionState,
{
    execution_state.set_program_counter_value(current_instruction_address.wrapping_add(4));
    Ok(())
}
