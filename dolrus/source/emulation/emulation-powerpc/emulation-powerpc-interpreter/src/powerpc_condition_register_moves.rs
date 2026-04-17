use common_errors::DolrusError;

pub trait PowerPcConditionRegisterMoveExecutionState {
    fn condition_register_value(&self) -> u32;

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

pub trait PowerPcConditionRegisterFieldMoveExecutionState {
    fn condition_register_field_value(
        &self,
        field_index: usize,
    ) -> Result<u8, DolrusError>;

    fn general_purpose_register_value(
        &self,
        register_index: usize,
    ) -> Result<u32, DolrusError>;

    fn set_condition_register_field_value(
        &mut self,
        field_index: usize,
        field_value: u8,
    ) -> Result<(), DolrusError>;

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    );
}

pub fn execute_move_from_condition_register<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    target_register_index: usize,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcConditionRegisterMoveExecutionState,
{
    execution_state.set_general_purpose_register_value(target_register_index, execution_state.condition_register_value())?;
    execution_state.set_program_counter_value(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub fn execute_move_to_condition_register_fields<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    source_register_index: usize,
    condition_register_field_mask: u8,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcConditionRegisterFieldMoveExecutionState,
{
    let source_register_value = execution_state.general_purpose_register_value(source_register_index)?;
    for field_index in 0..8 {
        let field_mask_bit = 0x80 >> field_index;
        if (condition_register_field_mask & field_mask_bit) == 0 {
            continue;
        }

        let field_shift = 28 - (field_index * 4);
        let field_value = ((source_register_value >> field_shift) & 0xF) as u8;
        execution_state.set_condition_register_field_value(field_index, field_value)?;
    }

    execution_state.set_program_counter_value(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub fn execute_move_condition_register_field<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    destination_field_index: usize,
    source_field_index: usize,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcConditionRegisterFieldMoveExecutionState,
{
    let source_field_value = execution_state.condition_register_field_value(source_field_index)?;
    execution_state.set_condition_register_field_value(destination_field_index, source_field_value)?;
    execution_state.set_program_counter_value(current_instruction_address.wrapping_add(4));
    Ok(())
}
