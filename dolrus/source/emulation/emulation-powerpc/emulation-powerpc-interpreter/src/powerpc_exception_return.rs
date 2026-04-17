use emulation_powerpc_core::MachineStateRegister;

pub trait PowerPcExceptionReturnExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister;

    fn save_restore_register_zero_value(&self) -> u32;

    fn save_restore_register_one_value(&self) -> u32;

    fn set_machine_state_register_value(
        &mut self,
        machine_state_register: MachineStateRegister,
    );

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    );
}

pub fn execute_return_from_interrupt<ExecutionState>(execution_state: &mut ExecutionState)
where
    ExecutionState: PowerPcExceptionReturnExecutionState,
{
    let restored_machine_state_register = MachineStateRegister::from_powerpc_bits(execution_state.save_restore_register_one_value());
    let restored_program_counter = execution_state.save_restore_register_zero_value() & !0x3;

    execution_state.set_machine_state_register_value(restored_machine_state_register);
    execution_state.set_program_counter_value(restored_program_counter);
}
