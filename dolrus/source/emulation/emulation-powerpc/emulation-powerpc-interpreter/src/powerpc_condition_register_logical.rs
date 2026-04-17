use common_errors::DolrusError;

pub trait PowerPcConditionRegisterLogicalExecutionState {
    fn condition_register_bit_value(
        &self,
        bit_index: usize,
    ) -> Result<bool, DolrusError>;

    fn set_condition_register_bit_value(
        &mut self,
        bit_index: usize,
        bit_value: bool,
    ) -> Result<(), DolrusError>;

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    );
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PowerPcConditionRegisterLogicalExecution {
    And,
    AndComplement,
    Equivalent,
    Nand,
    Nor,
    Or,
    OrComplement,
    Xor,
}

pub fn execute_condition_register_logical<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    logical_execution: PowerPcConditionRegisterLogicalExecution,
    destination_bit_index: usize,
    left_source_bit_index: usize,
    right_source_bit_index: usize,
) -> Result<(), DolrusError>
where
    ExecutionState: PowerPcConditionRegisterLogicalExecutionState,
{
    let left_source_bit_value = execution_state.condition_register_bit_value(left_source_bit_index)?;
    let right_source_bit_value = execution_state.condition_register_bit_value(right_source_bit_index)?;
    let destination_bit_value = match logical_execution {
        PowerPcConditionRegisterLogicalExecution::And => left_source_bit_value && right_source_bit_value,
        PowerPcConditionRegisterLogicalExecution::AndComplement => left_source_bit_value && !right_source_bit_value,
        PowerPcConditionRegisterLogicalExecution::Equivalent => left_source_bit_value == right_source_bit_value,
        PowerPcConditionRegisterLogicalExecution::Nand => !(left_source_bit_value && right_source_bit_value),
        PowerPcConditionRegisterLogicalExecution::Nor => !(left_source_bit_value || right_source_bit_value),
        PowerPcConditionRegisterLogicalExecution::Or => left_source_bit_value || right_source_bit_value,
        PowerPcConditionRegisterLogicalExecution::OrComplement => left_source_bit_value || !right_source_bit_value,
        PowerPcConditionRegisterLogicalExecution::Xor => left_source_bit_value ^ right_source_bit_value,
    };
    execution_state.set_condition_register_bit_value(destination_bit_index, destination_bit_value)?;
    execution_state.set_program_counter_value(current_instruction_address.wrapping_add(4));
    Ok(())
}
