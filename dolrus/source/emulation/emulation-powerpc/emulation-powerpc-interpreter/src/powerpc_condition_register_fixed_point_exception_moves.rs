use common_errors::DolrusError;

use crate::{PowerPcConditionRegisterFieldMoveExecutionState, PowerPcSpecialPurposeRegisterMoveExecutionState};

pub fn execute_move_condition_register_from_fixed_point_exception_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    destination_condition_register_field_index: usize,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcConditionRegisterFieldMoveExecutionState + PowerPcSpecialPurposeRegisterMoveExecutionState,
{
    let fixed_point_exception_register = execution_state.fixed_point_exception_register_value();
    execution_state.set_condition_register_field_value(destination_condition_register_field_index, fixed_point_exception_register.field_zero_value())?;
    execution_state.set_fixed_point_exception_register_value(fixed_point_exception_register.with_cleared_field_zero());
    PowerPcConditionRegisterFieldMoveExecutionState::set_program_counter_value(execution_state, current_instruction_address.wrapping_add(4));
    Ok(())
}
