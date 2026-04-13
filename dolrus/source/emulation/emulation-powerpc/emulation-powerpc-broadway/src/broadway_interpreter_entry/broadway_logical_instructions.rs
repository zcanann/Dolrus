use common_errors::DolrusError;

use crate::BroadwayExecutionState;

use super::broadway_decoder::{decode_base_register_index, decode_secondary_source_register_index, decode_source_register_index};

pub(super) fn execute_logical_or(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    if instruction_word & 1 != 0 {
        return Err(DolrusError::new(format!(
            "broadway interpreter only supports non-record logical or instructions today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        )));
    }

    let source_register_index = decode_source_register_index(instruction_word);
    let secondary_source_register_index = decode_secondary_source_register_index(instruction_word);
    let destination_register_index = decode_base_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let secondary_source_register_value = execution_state.general_purpose_register(secondary_source_register_index)?;

    execution_state.set_general_purpose_register(destination_register_index, source_register_value | secondary_source_register_value)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}
