use common_errors::DolrusError;

use crate::BroadwayExecutionState;

use super::broadway_decoder::{
    POWERPC_BRANCH_CONDITIONAL_TO_COUNT_SECONDARY_OPCODE, POWERPC_BRANCH_CONDITIONAL_TO_LINK_SECONDARY_OPCODE, decode_branch_condition_bit_index,
    decode_branch_conditional_offset, decode_branch_immediate_offset, decode_branch_options,
};

pub(super) fn execute_branch_immediate(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let next_instruction_address = current_instruction_address.wrapping_add(4);
    if instruction_word & 1 != 0 {
        execution_state.set_link_register(next_instruction_address);
    }

    let branch_target_offset = decode_branch_immediate_offset(instruction_word);
    let branch_target_address = if instruction_word & 0x2 != 0 {
        branch_target_offset as u32
    } else {
        current_instruction_address.wrapping_add_signed(branch_target_offset)
    };
    execution_state.set_program_counter(branch_target_address);
    Ok(())
}

pub(super) fn execute_branch_conditional_to_register(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let secondary_opcode = (instruction_word >> 1) & 0x3FF;
    let branch_target_address = match secondary_opcode {
        POWERPC_BRANCH_CONDITIONAL_TO_LINK_SECONDARY_OPCODE => execution_state.link_register() & !0x3,
        POWERPC_BRANCH_CONDITIONAL_TO_COUNT_SECONDARY_OPCODE => execution_state.count_register() & !0x3,
        _ => {
            return Err(DolrusError::new(format!(
                "broadway interpreter does not yet implement register branch opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
            )));
        }
    };
    let next_instruction_address = current_instruction_address.wrapping_add(4);
    if instruction_word & 1 != 0 {
        execution_state.set_link_register(next_instruction_address);
    }

    let should_branch = evaluate_branch_condition(
        execution_state,
        current_instruction_address,
        instruction_word,
        secondary_opcode == POWERPC_BRANCH_CONDITIONAL_TO_COUNT_SECONDARY_OPCODE,
    )?;
    let program_counter = if should_branch { branch_target_address } else { next_instruction_address };
    execution_state.set_program_counter(program_counter);
    Ok(())
}

pub(super) fn execute_branch_conditional_immediate(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let next_instruction_address = current_instruction_address.wrapping_add(4);
    if instruction_word & 1 != 0 {
        execution_state.set_link_register(next_instruction_address);
    }

    let should_branch = evaluate_branch_condition(execution_state, current_instruction_address, instruction_word, false)?;
    let program_counter = if should_branch {
        let branch_target_offset = decode_branch_conditional_offset(instruction_word);
        if instruction_word & 0x2 != 0 {
            branch_target_offset as u32
        } else {
            current_instruction_address.wrapping_add_signed(branch_target_offset)
        }
    } else {
        next_instruction_address
    };
    execution_state.set_program_counter(program_counter);
    Ok(())
}

fn evaluate_branch_condition(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    branch_target_uses_count_register: bool,
) -> Result<bool, DolrusError> {
    let branch_options = decode_branch_options(instruction_word);
    let bo0 = branch_option_bit(branch_options, 0);
    let bo1 = branch_option_bit(branch_options, 1);
    let bo2 = branch_option_bit(branch_options, 2);
    let bo3 = branch_option_bit(branch_options, 3);

    if branch_target_uses_count_register && !bo2 {
        return Err(DolrusError::new(format!(
            "broadway interpreter cannot execute branch-to-count opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X} because decrement-and-test CTR forms are invalid for bcctr"
        )));
    }

    let ctr_ok = if bo2 {
        true
    } else {
        let decremented_count_register = execution_state.count_register().wrapping_sub(1);
        execution_state.set_count_register(decremented_count_register);
        (decremented_count_register != 0) ^ bo3
    };
    let branch_condition_bit_index = decode_branch_condition_bit_index(instruction_word);
    let condition_register_bit = execution_state.condition_register_bit(branch_condition_bit_index)?;
    let cond_ok = bo0 || (condition_register_bit == bo1);
    Ok(ctr_ok && cond_ok)
}

fn branch_option_bit(
    branch_options: u32,
    bit_index: u32,
) -> bool {
    ((branch_options >> (4 - bit_index)) & 1) != 0
}
