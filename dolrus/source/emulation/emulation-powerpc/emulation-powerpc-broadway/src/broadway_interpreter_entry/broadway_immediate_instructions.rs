use common_errors::DolrusError;

use crate::BroadwayExecutionState;

use super::broadway_decoder::{
    decode_base_register_index, decode_compare_word_length_is_64_bit, decode_condition_register_field_index, decode_destination_register_index,
    decode_secondary_source_register_index, decode_signed_immediate, decode_source_register_index, decode_unsigned_immediate,
};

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

pub(super) fn execute_compare_immediate(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    if decode_compare_word_length_is_64_bit(instruction_word) {
        return Err(DolrusError::new(format!(
            "broadway interpreter only supports 32-bit compare-immediate instructions today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        )));
    }

    let condition_register_field_index = decode_condition_register_field_index(instruction_word);
    let register_index = decode_base_register_index(instruction_word);
    let register_value = execution_state.general_purpose_register(register_index)? as i32;
    let immediate_value = decode_signed_immediate(instruction_word);
    set_condition_register_field_from_comparison(execution_state, condition_register_field_index, register_value.cmp(&immediate_value))?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_compare_logical_immediate(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    if decode_compare_word_length_is_64_bit(instruction_word) {
        return Err(DolrusError::new(format!(
            "broadway interpreter only supports 32-bit compare-logical-immediate instructions today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        )));
    }

    let condition_register_field_index = decode_condition_register_field_index(instruction_word);
    let register_index = decode_base_register_index(instruction_word);
    let register_value = execution_state.general_purpose_register(register_index)?;
    let immediate_value = decode_unsigned_immediate(instruction_word);
    set_condition_register_field_from_comparison(execution_state, condition_register_field_index, register_value.cmp(&immediate_value))?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_compare(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    if decode_compare_word_length_is_64_bit(instruction_word) {
        return Err(DolrusError::new(format!(
            "broadway interpreter only supports 32-bit compare-register instructions today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        )));
    }

    let condition_register_field_index = decode_condition_register_field_index(instruction_word);
    let left_register_index = decode_base_register_index(instruction_word);
    let right_register_index = decode_secondary_source_register_index(instruction_word);
    let left_register_value = execution_state.general_purpose_register(left_register_index)? as i32;
    let right_register_value = execution_state.general_purpose_register(right_register_index)? as i32;
    set_condition_register_field_from_comparison(execution_state, condition_register_field_index, left_register_value.cmp(&right_register_value))?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_compare_logical(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    if decode_compare_word_length_is_64_bit(instruction_word) {
        return Err(DolrusError::new(format!(
            "broadway interpreter only supports 32-bit compare-logical-register instructions today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        )));
    }

    let condition_register_field_index = decode_condition_register_field_index(instruction_word);
    let left_register_index = decode_base_register_index(instruction_word);
    let right_register_index = decode_secondary_source_register_index(instruction_word);
    let left_register_value = execution_state.general_purpose_register(left_register_index)?;
    let right_register_value = execution_state.general_purpose_register(right_register_index)?;
    set_condition_register_field_from_comparison(execution_state, condition_register_field_index, left_register_value.cmp(&right_register_value))?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn set_condition_register_field_from_i32_result(
    execution_state: &mut BroadwayExecutionState,
    field_index: usize,
    result_value: i32,
) -> Result<(), DolrusError> {
    set_condition_register_field_from_comparison(execution_state, field_index, result_value.cmp(&0))
}

fn set_condition_register_field_from_comparison(
    execution_state: &mut BroadwayExecutionState,
    field_index: usize,
    comparison: std::cmp::Ordering,
) -> Result<(), DolrusError> {
    let condition_register_field_value = match comparison {
        std::cmp::Ordering::Less => 0x8,
        std::cmp::Ordering::Greater => 0x4,
        std::cmp::Ordering::Equal => 0x2,
    };
    execution_state.set_condition_register_field(field_index, condition_register_field_value)
}
