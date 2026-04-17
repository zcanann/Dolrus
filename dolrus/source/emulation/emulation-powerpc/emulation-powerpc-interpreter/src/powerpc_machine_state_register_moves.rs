use common_errors::DolrusError;
use emulation_powerpc_core::MachineStateRegister;

pub trait PowerPcMachineStateRegisterMoveExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister;

    fn general_purpose_register_value(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError>;

    fn set_machine_state_register_value(
        &mut self,
        machine_state_register: MachineStateRegister,
    );

    fn set_general_purpose_register_value(
        &mut self,
        register_index: usize,
        register_value: u32,
    ) -> Result<(), DolrusError>;

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    );
}

pub fn execute_move_from_machine_state_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    target_register_index: usize,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcMachineStateRegisterMoveExecutionState,
{
    execution_state.set_general_purpose_register_value(target_register_index, execution_state.machine_state_register_value().to_powerpc_bits())?;
    execution_state.set_program_counter_value(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub fn execute_move_to_machine_state_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    source_register_index: usize,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcMachineStateRegisterMoveExecutionState,
{
    let source_register_value = execution_state.general_purpose_register_value(source_register_index)?;
    execution_state.set_machine_state_register_value(MachineStateRegister::from_powerpc_bits(source_register_value));
    execution_state.set_program_counter_value(current_instruction_address.wrapping_add(4));
    Ok(())
}
