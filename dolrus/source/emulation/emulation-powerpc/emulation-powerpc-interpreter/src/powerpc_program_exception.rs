use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

pub const POWERPC_PROGRAM_VECTOR_ADDRESS: u32 = 0x8000_0700;

pub trait PowerPcProgramExceptionExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister;

    fn set_srr0_value(
        &mut self,
        srr0: u32,
    );

    fn set_srr1_value(
        &mut self,
        srr1: u32,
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

pub fn execute_privileged_instruction_program_exception<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
) where
    ExecutionState: PowerPcProgramExceptionExecutionState,
{
    let saved_machine_state_register = execution_state.machine_state_register_value();

    execution_state.set_srr0_value(current_instruction_address);
    execution_state.set_srr1_value(saved_machine_state_register.to_powerpc_bits());
    execution_state.set_machine_state_register_value(MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false));
    execution_state.set_program_counter_value(POWERPC_PROGRAM_VECTOR_ADDRESS);
}
