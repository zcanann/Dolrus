use common_errors::DolrusError;
use emulation_powerpc_interpreter::{
    InterpreterStepBudget, InterpreterStopReason, PowerPcAddressTranslationError, PowerPcConditionRegisterLogicalExecution, PowerPcInterpreterRunOutcome,
    advance_powerpc_instruction_timing, execute_condition_register_logical, execute_move_condition_register_field,
    execute_move_condition_register_from_fixed_point_exception_register, execute_move_from_condition_register, execute_move_from_indexed_segment_register,
    execute_move_from_machine_state_register, execute_move_from_segment_register, execute_move_from_special_purpose_register,
    execute_move_to_condition_register_fields, execute_move_to_indexed_segment_register, execute_move_to_machine_state_register,
    execute_move_to_segment_register, execute_move_to_special_purpose_register, execute_pending_decrementer_exception, execute_return_from_interrupt,
    execute_storage_exception_from_address_translation_fault, execute_synchronization_barrier, execute_system_call,
    try_translate_instruction_effective_address,
};

use crate::{BroadwayExecutionState, BroadwayMemoryAccess, BroadwayPageTableMemoryAccess};

use super::broadway_branch_instructions::{execute_branch_conditional_immediate, execute_branch_conditional_to_register, execute_branch_immediate};
use super::broadway_decoder::{
    POWERPC_COMPARE_LOGICAL_SECONDARY_OPCODE, POWERPC_COMPARE_SECONDARY_OPCODE, POWERPC_CONDITION_REGISTER_AND_COMPLEMENT_SECONDARY_OPCODE,
    POWERPC_CONDITION_REGISTER_AND_SECONDARY_OPCODE, POWERPC_CONDITION_REGISTER_EQUIVALENT_SECONDARY_OPCODE, POWERPC_CONDITION_REGISTER_NAND_SECONDARY_OPCODE,
    POWERPC_CONDITION_REGISTER_NOR_SECONDARY_OPCODE, POWERPC_CONDITION_REGISTER_OR_COMPLEMENT_SECONDARY_OPCODE, POWERPC_CONDITION_REGISTER_OR_SECONDARY_OPCODE,
    POWERPC_CONDITION_REGISTER_XOR_SECONDARY_OPCODE, POWERPC_EIEIO_SECONDARY_OPCODE, POWERPC_ISYNC_SECONDARY_OPCODE,
    POWERPC_MOVE_CONDITION_REGISTER_FIELD_SECONDARY_OPCODE, POWERPC_MOVE_FROM_CONDITION_REGISTER_SECONDARY_OPCODE,
    POWERPC_MOVE_FROM_MACHINE_STATE_REGISTER_SECONDARY_OPCODE, POWERPC_MOVE_FROM_SEGMENT_REGISTER_INDEXED_SECONDARY_OPCODE,
    POWERPC_MOVE_FROM_SEGMENT_REGISTER_SECONDARY_OPCODE, POWERPC_MOVE_FROM_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE,
    POWERPC_MOVE_TO_CONDITION_REGISTER_FIELDS_SECONDARY_OPCODE, POWERPC_MOVE_TO_CONDITION_REGISTER_FROM_FIXED_POINT_EXCEPTION_REGISTER_SECONDARY_OPCODE,
    POWERPC_MOVE_TO_MACHINE_STATE_REGISTER_SECONDARY_OPCODE, POWERPC_MOVE_TO_SEGMENT_REGISTER_INDEXED_SECONDARY_OPCODE,
    POWERPC_MOVE_TO_SEGMENT_REGISTER_SECONDARY_OPCODE, POWERPC_MOVE_TO_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE, POWERPC_OR_SECONDARY_OPCODE,
    POWERPC_PRIMARY_OPCODE_ADDI, POWERPC_PRIMARY_OPCODE_ADDIS, POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_IMMEDIATE,
    POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_TO_REGISTER, POWERPC_PRIMARY_OPCODE_BRANCH_IMMEDIATE, POWERPC_PRIMARY_OPCODE_COMPARE_IMMEDIATE,
    POWERPC_PRIMARY_OPCODE_COMPARE_LOGICAL_IMMEDIATE, POWERPC_PRIMARY_OPCODE_EXTENDED, POWERPC_PRIMARY_OPCODE_LBZ, POWERPC_PRIMARY_OPCODE_LBZU,
    POWERPC_PRIMARY_OPCODE_LHZ, POWERPC_PRIMARY_OPCODE_LHZU, POWERPC_PRIMARY_OPCODE_LWZ, POWERPC_PRIMARY_OPCODE_LWZU, POWERPC_PRIMARY_OPCODE_ORI,
    POWERPC_PRIMARY_OPCODE_ORIS, POWERPC_PRIMARY_OPCODE_STB, POWERPC_PRIMARY_OPCODE_STBU, POWERPC_PRIMARY_OPCODE_STH, POWERPC_PRIMARY_OPCODE_STHU,
    POWERPC_PRIMARY_OPCODE_STW, POWERPC_PRIMARY_OPCODE_STWU, POWERPC_PRIMARY_OPCODE_SYSTEM_CALL, POWERPC_RETURN_FROM_INTERRUPT_SECONDARY_OPCODE,
    POWERPC_SYNC_SECONDARY_OPCODE, decode_condition_register_field_index, decode_condition_register_field_mask,
    decode_destination_condition_register_bit_index, decode_left_source_condition_register_bit_index, decode_right_source_condition_register_bit_index,
    decode_secondary_source_register_index, decode_segment_register_index, decode_source_condition_register_field_index, decode_source_register_index,
    decode_special_purpose_register_index, decode_target_register_index,
};
use super::broadway_immediate_instructions::{
    execute_add_immediate, execute_add_immediate_shifted, execute_compare, execute_compare_immediate, execute_compare_logical,
    execute_compare_logical_immediate, execute_or_immediate, execute_or_immediate_shifted,
};
use super::broadway_logical_instructions::execute_logical_or;
use super::broadway_memory_instructions::{
    execute_load_byte_and_zero, execute_load_byte_and_zero_with_update, execute_load_halfword_and_zero, execute_load_halfword_and_zero_with_update,
    execute_load_word_and_zero, execute_load_word_and_zero_with_update, execute_store_byte, execute_store_byte_with_update, execute_store_halfword,
    execute_store_halfword_with_update, execute_store_word, execute_store_word_with_update,
};
pub fn execute_broadway_instructions<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    step_budget: InterpreterStepBudget,
    memory_access: &mut MemoryAccess,
) -> Result<PowerPcInterpreterRunOutcome, DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let mut executed_instruction_count = 0;
    while executed_instruction_count < step_budget.instruction_count() {
        let current_instruction_address = execution_state.program_counter();
        let translated_instruction_address = match try_translate_instruction_effective_address(
            execution_state,
            current_instruction_address,
            &mut BroadwayPageTableMemoryAccess::new(memory_access),
        ) {
            Ok(translated_instruction_address) => translated_instruction_address,
            Err(PowerPcAddressTranslationError::Fault(translation_fault)) => {
                execute_storage_exception_from_address_translation_fault(execution_state, current_instruction_address, translation_fault);
                let decrementer_value_before_timing_tick = execution_state.decrementer();
                advance_powerpc_instruction_timing(execution_state);
                execute_pending_decrementer_exception(execution_state, decrementer_value_before_timing_tick);
                executed_instruction_count += 1;
                continue;
            }
            Err(PowerPcAddressTranslationError::Fatal(error)) => {
                return Err(error);
            }
        };
        let instruction_word = memory_access.fetch_instruction_u32(translated_instruction_address)?;
        execute_broadway_instruction_word(execution_state, current_instruction_address, instruction_word, memory_access)?;
        let decrementer_value_before_timing_tick = execution_state.decrementer();
        advance_powerpc_instruction_timing(execution_state);
        execute_pending_decrementer_exception(execution_state, decrementer_value_before_timing_tick);
        executed_instruction_count += 1;
    }

    Ok(PowerPcInterpreterRunOutcome::new(
        executed_instruction_count,
        InterpreterStopReason::BudgetExhausted,
    ))
}

fn execute_broadway_instruction_word<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let primary_opcode = instruction_word >> 26;
    match primary_opcode {
        POWERPC_PRIMARY_OPCODE_COMPARE_LOGICAL_IMMEDIATE => execute_compare_logical_immediate(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_COMPARE_IMMEDIATE => execute_compare_immediate(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_ADDI => execute_add_immediate(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_ADDIS => execute_add_immediate_shifted(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_IMMEDIATE => {
            execute_branch_conditional_immediate(execution_state, current_instruction_address, instruction_word)
        }
        POWERPC_PRIMARY_OPCODE_SYSTEM_CALL => {
            execute_system_call(execution_state, current_instruction_address);
            Ok(())
        }
        POWERPC_PRIMARY_OPCODE_BRANCH_IMMEDIATE => execute_branch_immediate(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_TO_REGISTER => execute_primary_opcode_19(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_ORI => execute_or_immediate(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_ORIS => execute_or_immediate_shifted(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_EXTENDED => execute_extended_opcode(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_LWZ => execute_load_word_and_zero(execution_state, current_instruction_address, instruction_word, memory_access),
        POWERPC_PRIMARY_OPCODE_LWZU => execute_load_word_and_zero_with_update(execution_state, current_instruction_address, instruction_word, memory_access),
        POWERPC_PRIMARY_OPCODE_LBZ => execute_load_byte_and_zero(execution_state, current_instruction_address, instruction_word, memory_access),
        POWERPC_PRIMARY_OPCODE_LBZU => execute_load_byte_and_zero_with_update(execution_state, current_instruction_address, instruction_word, memory_access),
        POWERPC_PRIMARY_OPCODE_STB => execute_store_byte(execution_state, current_instruction_address, instruction_word, memory_access),
        POWERPC_PRIMARY_OPCODE_STBU => execute_store_byte_with_update(execution_state, current_instruction_address, instruction_word, memory_access),
        POWERPC_PRIMARY_OPCODE_LHZ => execute_load_halfword_and_zero(execution_state, current_instruction_address, instruction_word, memory_access),
        POWERPC_PRIMARY_OPCODE_LHZU => {
            execute_load_halfword_and_zero_with_update(execution_state, current_instruction_address, instruction_word, memory_access)
        }
        POWERPC_PRIMARY_OPCODE_STH => execute_store_halfword(execution_state, current_instruction_address, instruction_word, memory_access),
        POWERPC_PRIMARY_OPCODE_STHU => execute_store_halfword_with_update(execution_state, current_instruction_address, instruction_word, memory_access),
        POWERPC_PRIMARY_OPCODE_STW => execute_store_word(execution_state, current_instruction_address, instruction_word, memory_access),
        POWERPC_PRIMARY_OPCODE_STWU => execute_store_word_with_update(execution_state, current_instruction_address, instruction_word, memory_access),
        _ => Err(DolrusError::new(format!(
            "broadway interpreter does not yet implement opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        ))),
    }
}

fn execute_primary_opcode_19(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let secondary_opcode = (instruction_word >> 1) & 0x3FF;
    match secondary_opcode {
        POWERPC_MOVE_CONDITION_REGISTER_FIELD_SECONDARY_OPCODE => execute_move_condition_register_field(
            execution_state,
            current_instruction_address,
            decode_condition_register_field_index(instruction_word),
            decode_source_condition_register_field_index(instruction_word),
        ),
        POWERPC_CONDITION_REGISTER_NOR_SECONDARY_OPCODE => execute_condition_register_logical(
            execution_state,
            current_instruction_address,
            PowerPcConditionRegisterLogicalExecution::Nor,
            decode_destination_condition_register_bit_index(instruction_word),
            decode_left_source_condition_register_bit_index(instruction_word),
            decode_right_source_condition_register_bit_index(instruction_word),
        ),
        POWERPC_CONDITION_REGISTER_AND_COMPLEMENT_SECONDARY_OPCODE => execute_condition_register_logical(
            execution_state,
            current_instruction_address,
            PowerPcConditionRegisterLogicalExecution::AndComplement,
            decode_destination_condition_register_bit_index(instruction_word),
            decode_left_source_condition_register_bit_index(instruction_word),
            decode_right_source_condition_register_bit_index(instruction_word),
        ),
        POWERPC_CONDITION_REGISTER_XOR_SECONDARY_OPCODE => execute_condition_register_logical(
            execution_state,
            current_instruction_address,
            PowerPcConditionRegisterLogicalExecution::Xor,
            decode_destination_condition_register_bit_index(instruction_word),
            decode_left_source_condition_register_bit_index(instruction_word),
            decode_right_source_condition_register_bit_index(instruction_word),
        ),
        POWERPC_CONDITION_REGISTER_NAND_SECONDARY_OPCODE => execute_condition_register_logical(
            execution_state,
            current_instruction_address,
            PowerPcConditionRegisterLogicalExecution::Nand,
            decode_destination_condition_register_bit_index(instruction_word),
            decode_left_source_condition_register_bit_index(instruction_word),
            decode_right_source_condition_register_bit_index(instruction_word),
        ),
        POWERPC_CONDITION_REGISTER_AND_SECONDARY_OPCODE => execute_condition_register_logical(
            execution_state,
            current_instruction_address,
            PowerPcConditionRegisterLogicalExecution::And,
            decode_destination_condition_register_bit_index(instruction_word),
            decode_left_source_condition_register_bit_index(instruction_word),
            decode_right_source_condition_register_bit_index(instruction_word),
        ),
        POWERPC_CONDITION_REGISTER_EQUIVALENT_SECONDARY_OPCODE => execute_condition_register_logical(
            execution_state,
            current_instruction_address,
            PowerPcConditionRegisterLogicalExecution::Equivalent,
            decode_destination_condition_register_bit_index(instruction_word),
            decode_left_source_condition_register_bit_index(instruction_word),
            decode_right_source_condition_register_bit_index(instruction_word),
        ),
        POWERPC_CONDITION_REGISTER_OR_COMPLEMENT_SECONDARY_OPCODE => execute_condition_register_logical(
            execution_state,
            current_instruction_address,
            PowerPcConditionRegisterLogicalExecution::OrComplement,
            decode_destination_condition_register_bit_index(instruction_word),
            decode_left_source_condition_register_bit_index(instruction_word),
            decode_right_source_condition_register_bit_index(instruction_word),
        ),
        POWERPC_CONDITION_REGISTER_OR_SECONDARY_OPCODE => execute_condition_register_logical(
            execution_state,
            current_instruction_address,
            PowerPcConditionRegisterLogicalExecution::Or,
            decode_destination_condition_register_bit_index(instruction_word),
            decode_left_source_condition_register_bit_index(instruction_word),
            decode_right_source_condition_register_bit_index(instruction_word),
        ),
        POWERPC_RETURN_FROM_INTERRUPT_SECONDARY_OPCODE => {
            execute_return_from_interrupt(execution_state, current_instruction_address);
            Ok(())
        }
        POWERPC_ISYNC_SECONDARY_OPCODE => execute_synchronization_barrier(execution_state, current_instruction_address),
        _ => execute_branch_conditional_to_register(execution_state, current_instruction_address, instruction_word),
    }
}

fn execute_extended_opcode(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let secondary_opcode = (instruction_word >> 1) & 0x3FF;
    match secondary_opcode {
        POWERPC_COMPARE_SECONDARY_OPCODE => execute_compare(execution_state, current_instruction_address, instruction_word),
        POWERPC_MOVE_FROM_CONDITION_REGISTER_SECONDARY_OPCODE => {
            execute_move_from_condition_register(execution_state, current_instruction_address, decode_target_register_index(instruction_word))
        }
        POWERPC_MOVE_FROM_MACHINE_STATE_REGISTER_SECONDARY_OPCODE => {
            execute_move_from_machine_state_register(execution_state, current_instruction_address, decode_target_register_index(instruction_word))
        }
        POWERPC_MOVE_FROM_SEGMENT_REGISTER_SECONDARY_OPCODE => execute_move_from_segment_register(
            execution_state,
            current_instruction_address,
            decode_target_register_index(instruction_word),
            decode_segment_register_index(instruction_word),
        ),
        POWERPC_MOVE_TO_CONDITION_REGISTER_FIELDS_SECONDARY_OPCODE => execute_move_to_condition_register_fields(
            execution_state,
            current_instruction_address,
            decode_source_register_index(instruction_word),
            decode_condition_register_field_mask(instruction_word),
        ),
        POWERPC_COMPARE_LOGICAL_SECONDARY_OPCODE => execute_compare_logical(execution_state, current_instruction_address, instruction_word),
        POWERPC_MOVE_FROM_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE => execute_move_from_special_purpose_register(
            execution_state,
            current_instruction_address,
            instruction_word,
            decode_target_register_index(instruction_word),
            decode_special_purpose_register_index(instruction_word),
        ),
        POWERPC_MOVE_FROM_SEGMENT_REGISTER_INDEXED_SECONDARY_OPCODE => execute_move_from_indexed_segment_register(
            execution_state,
            current_instruction_address,
            decode_target_register_index(instruction_word),
            decode_secondary_source_register_index(instruction_word),
        ),
        POWERPC_MOVE_TO_CONDITION_REGISTER_FROM_FIXED_POINT_EXCEPTION_REGISTER_SECONDARY_OPCODE => {
            execute_move_condition_register_from_fixed_point_exception_register(
                execution_state,
                current_instruction_address,
                decode_condition_register_field_index(instruction_word),
            )
        }
        POWERPC_OR_SECONDARY_OPCODE => execute_logical_or(execution_state, current_instruction_address, instruction_word),
        POWERPC_SYNC_SECONDARY_OPCODE | POWERPC_EIEIO_SECONDARY_OPCODE => execute_synchronization_barrier(execution_state, current_instruction_address),
        POWERPC_MOVE_TO_MACHINE_STATE_REGISTER_SECONDARY_OPCODE => {
            execute_move_to_machine_state_register(execution_state, current_instruction_address, decode_source_register_index(instruction_word))
        }
        POWERPC_MOVE_TO_SEGMENT_REGISTER_SECONDARY_OPCODE => execute_move_to_segment_register(
            execution_state,
            current_instruction_address,
            decode_source_register_index(instruction_word),
            decode_segment_register_index(instruction_word),
        ),
        POWERPC_MOVE_TO_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE => execute_move_to_special_purpose_register(
            execution_state,
            current_instruction_address,
            instruction_word,
            decode_source_register_index(instruction_word),
            decode_special_purpose_register_index(instruction_word),
        ),
        POWERPC_MOVE_TO_SEGMENT_REGISTER_INDEXED_SECONDARY_OPCODE => execute_move_to_indexed_segment_register(
            execution_state,
            current_instruction_address,
            decode_source_register_index(instruction_word),
            decode_secondary_source_register_index(instruction_word),
        ),
        _ => Err(DolrusError::new(format!(
            "broadway interpreter does not yet implement extended opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        ))),
    }
}
