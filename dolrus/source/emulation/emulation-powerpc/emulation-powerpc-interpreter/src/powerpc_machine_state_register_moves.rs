use common_errors::DolrusError;
use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use crate::{PowerPcProgramExceptionExecutionState, execute_privileged_instruction_program_exception};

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
    ExecutionState: PowerPcMachineStateRegisterMoveExecutionState + PowerPcProgramExceptionExecutionState,
{
    if PowerPcProgramExceptionExecutionState::machine_state_register_value(execution_state).privilege_level == PowerPcPrivilegeLevel::User {
        execute_privileged_instruction_program_exception(execution_state, current_instruction_address);
        return Ok(());
    }

    execution_state.set_general_purpose_register_value(
        target_register_index,
        PowerPcMachineStateRegisterMoveExecutionState::machine_state_register_value(execution_state).to_powerpc_bits(),
    )?;
    PowerPcMachineStateRegisterMoveExecutionState::set_program_counter_value(execution_state, current_instruction_address.wrapping_add(4));
    Ok(())
}

pub fn execute_move_to_machine_state_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    source_register_index: usize,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcMachineStateRegisterMoveExecutionState + PowerPcProgramExceptionExecutionState,
{
    if PowerPcProgramExceptionExecutionState::machine_state_register_value(execution_state).privilege_level == PowerPcPrivilegeLevel::User {
        execute_privileged_instruction_program_exception(execution_state, current_instruction_address);
        return Ok(());
    }

    let source_register_value = execution_state.general_purpose_register_value(source_register_index)?;
    PowerPcMachineStateRegisterMoveExecutionState::set_machine_state_register_value(
        execution_state,
        MachineStateRegister::from_powerpc_bits(source_register_value),
    );
    PowerPcMachineStateRegisterMoveExecutionState::set_program_counter_value(execution_state, current_instruction_address.wrapping_add(4));
    Ok(())
}
