use common_errors::DolrusError;

use crate::BroadwayExecutionState;

use super::broadway_decoder::{
    POWERPC_BRANCH_CONDITIONAL_TO_COUNT_SECONDARY_OPCODE, POWERPC_BRANCH_CONDITIONAL_TO_LINK_SECONDARY_OPCODE, POWERPC_UNCONDITIONAL_BRANCH_OPTIONS,
    decode_branch_immediate_offset,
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
    let branch_target_kind = match secondary_opcode {
        POWERPC_BRANCH_CONDITIONAL_TO_LINK_SECONDARY_OPCODE => "link",
        POWERPC_BRANCH_CONDITIONAL_TO_COUNT_SECONDARY_OPCODE => "count",
        _ => unreachable!(),
    };

    let branch_options = (instruction_word >> 21) & 0x1F;
    let branch_condition_bit_index = (instruction_word >> 16) & 0x1F;
    if branch_options != POWERPC_UNCONDITIONAL_BRANCH_OPTIONS || branch_condition_bit_index != 0 {
        return Err(DolrusError::new(format!(
            "broadway interpreter only supports unconditional branch-to-{branch_target_kind} instructions today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        )));
    }
    let next_instruction_address = current_instruction_address.wrapping_add(4);
    if instruction_word & 1 != 0 {
        execution_state.set_link_register(next_instruction_address);
    }
    execution_state.set_program_counter(branch_target_address);
    Ok(())
}
