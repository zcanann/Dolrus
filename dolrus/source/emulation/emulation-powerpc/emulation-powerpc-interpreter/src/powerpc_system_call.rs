use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

pub const POWERPC_SYSTEM_CALL_VECTOR_ADDRESS: u32 = 0x8000_0C00;

pub trait PowerPcSystemCallExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister;

    fn set_save_restore_register_zero_value(
        &mut self,
        save_restore_register_zero: u32,
    );

    fn set_save_restore_register_one_value(
        &mut self,
        save_restore_register_one: u32,
    );

    fn set_machine_state_register_value(
        &mut self,
        machine_state_register: MachineStateRegister,
    );

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    );
}

pub fn execute_system_call<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
) where
    ExecutionState: PowerPcSystemCallExecutionState,
{
    let saved_machine_state_register = execution_state.machine_state_register_value();

    execution_state.set_save_restore_register_zero_value(current_instruction_address.wrapping_add(4));
    execution_state.set_save_restore_register_one_value(saved_machine_state_register.to_powerpc_bits());
    execution_state.set_machine_state_register_value(MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false));
    execution_state.set_program_counter_value(POWERPC_SYSTEM_CALL_VECTOR_ADDRESS);
}
