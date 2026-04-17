use common_errors::DolrusError;

use crate::BroadwayExecutionState;

use super::broadway_decoder::decode_target_register_index;

pub(super) fn execute_move_from_condition_register(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let target_register_index = decode_target_register_index(instruction_word);

    execution_state.set_general_purpose_register(target_register_index, execution_state.condition_register())?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}
