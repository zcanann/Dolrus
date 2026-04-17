use common_errors::DolrusError;

use crate::BroadwayExecutionState;

use super::broadway_decoder::{
    POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX, POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX, decode_source_register_index,
    decode_special_purpose_register_index, decode_target_register_index,
};

pub(super) fn execute_move_from_special_purpose_register(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let target_register_index = decode_target_register_index(instruction_word);
    let special_purpose_register_index = decode_special_purpose_register_index(instruction_word);
    let special_purpose_register_value = match special_purpose_register_index {
        POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.count_register(),
        POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.link_register(),
        _ => {
            return Err(DolrusError::new(format!(
                "broadway interpreter only supports count-register and link-register special-purpose register moves today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
            )));
        }
    };

    execution_state.set_general_purpose_register(target_register_index, special_purpose_register_value)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_move_to_special_purpose_register(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let source_register_index = decode_source_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let special_purpose_register_index = decode_special_purpose_register_index(instruction_word);
    match special_purpose_register_index {
        POWERPC_COUNT_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.set_count_register(source_register_value),
        POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.set_link_register(source_register_value),
        _ => {
            return Err(DolrusError::new(format!(
                "broadway interpreter only supports count-register and link-register special-purpose register moves today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
            )));
        }
    }

    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}
