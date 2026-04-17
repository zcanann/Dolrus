use common_errors::DolrusError;

use crate::BroadwayExecutionState;

use super::broadway_decoder::{decode_base_register_index, decode_secondary_source_register_index, decode_source_register_index};
use super::broadway_immediate_instructions::set_condition_register_field_from_i32_result;

pub(super) fn execute_logical_or(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let source_register_index = decode_source_register_index(instruction_word);
    let secondary_source_register_index = decode_secondary_source_register_index(instruction_word);
    let destination_register_index = decode_base_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let secondary_source_register_value = execution_state.general_purpose_register(secondary_source_register_index)?;
    let result_value = source_register_value | secondary_source_register_value;

    execution_state.set_general_purpose_register(destination_register_index, result_value)?;
    if instruction_word & 1 != 0 {
        set_condition_register_field_from_i32_result(execution_state, 0, result_value as i32)?;
    }
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}
