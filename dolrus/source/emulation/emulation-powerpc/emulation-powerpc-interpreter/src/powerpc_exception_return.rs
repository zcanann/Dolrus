use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use crate::{PowerPcProgramExceptionExecutionState, execute_privileged_instruction_program_exception};

pub trait PowerPcExceptionReturnExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister;

    fn srr0_value(&self) -> u32;

    fn srr1_value(&self) -> u32;

    fn set_machine_state_register_value(
        &mut self,
        machine_state_register: MachineStateRegister,
    );

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    );
}

pub fn execute_return_from_interrupt<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
) where
    ExecutionState: PowerPcExceptionReturnExecutionState + PowerPcProgramExceptionExecutionState,
{
    if PowerPcProgramExceptionExecutionState::machine_state_register_value(execution_state).privilege_level == PowerPcPrivilegeLevel::User {
        execute_privileged_instruction_program_exception(execution_state, current_instruction_address);
        return;
    }

    let restored_machine_state_register = MachineStateRegister::from_powerpc_bits(execution_state.srr1_value());
    let restored_program_counter = execution_state.srr0_value() & !0x3;

    PowerPcExceptionReturnExecutionState::set_machine_state_register_value(execution_state, restored_machine_state_register);
    PowerPcExceptionReturnExecutionState::set_program_counter_value(execution_state, restored_program_counter);
}
