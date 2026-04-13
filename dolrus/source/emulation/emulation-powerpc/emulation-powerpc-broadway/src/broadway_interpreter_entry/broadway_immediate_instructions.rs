use common_errors::DolrusError;

use crate::BroadwayExecutionState;

use super::broadway_decoder::{decode_base_register_index, decode_destination_register_index, decode_signed_immediate, decode_source_register_index};

pub(super) fn execute_add_immediate(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let destination_register_index = decode_destination_register_index(instruction_word);
    let base_register_index = decode_base_register_index(instruction_word);
    let immediate_value = decode_signed_immediate(instruction_word) as u32;
    let base_register_value = if base_register_index == 0 {
        0
    } else {
        execution_state.general_purpose_register(base_register_index)?
    };

    execution_state.set_general_purpose_register(destination_register_index, base_register_value.wrapping_add(immediate_value))?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_add_immediate_shifted(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let destination_register_index = decode_destination_register_index(instruction_word);
    let base_register_index = decode_base_register_index(instruction_word);
    let immediate_value = ((decode_signed_immediate(instruction_word) as u32) << 16) as u32;
    let base_register_value = if base_register_index == 0 {
        0
    } else {
        execution_state.general_purpose_register(base_register_index)?
    };

    execution_state.set_general_purpose_register(destination_register_index, base_register_value.wrapping_add(immediate_value))?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_or_immediate(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let source_register_index = decode_source_register_index(instruction_word);
    let destination_register_index = decode_base_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let immediate_value = instruction_word & 0xFFFF;

    execution_state.set_general_purpose_register(destination_register_index, source_register_value | immediate_value)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_or_immediate_shifted(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let source_register_index = decode_source_register_index(instruction_word);
    let destination_register_index = decode_base_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let immediate_value = (instruction_word & 0xFFFF) << 16;

    execution_state.set_general_purpose_register(destination_register_index, source_register_value | immediate_value)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}
