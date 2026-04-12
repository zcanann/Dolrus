use common_errors::DolrusError;
use emulation_powerpc_interpreter::{InterpreterStepBudget, InterpreterStopReason, PowerPcInterpreterRunOutcome};

use crate::{BroadwayExecutionState, BroadwayMemoryAccess};

const POWERPC_PRIMARY_OPCODE_ADDI: u32 = 14;
const POWERPC_PRIMARY_OPCODE_ADDIS: u32 = 15;
const POWERPC_PRIMARY_OPCODE_BRANCH_IMMEDIATE: u32 = 18;
const POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_TO_REGISTER: u32 = 19;
const POWERPC_PRIMARY_OPCODE_ORI: u32 = 24;
const POWERPC_PRIMARY_OPCODE_ORIS: u32 = 25;
const POWERPC_PRIMARY_OPCODE_EXTENDED: u32 = 31;
const POWERPC_PRIMARY_OPCODE_LWZ: u32 = 32;
const POWERPC_PRIMARY_OPCODE_LWZU: u32 = 33;
const POWERPC_PRIMARY_OPCODE_LBZ: u32 = 34;
const POWERPC_PRIMARY_OPCODE_LBZU: u32 = 35;
const POWERPC_PRIMARY_OPCODE_STW: u32 = 36;
const POWERPC_PRIMARY_OPCODE_STWU: u32 = 37;
const POWERPC_PRIMARY_OPCODE_STB: u32 = 38;
const POWERPC_PRIMARY_OPCODE_STBU: u32 = 39;
const POWERPC_PRIMARY_OPCODE_LHZ: u32 = 40;
const POWERPC_PRIMARY_OPCODE_LHZU: u32 = 41;
const POWERPC_PRIMARY_OPCODE_STH: u32 = 44;
const POWERPC_PRIMARY_OPCODE_STHU: u32 = 45;
const POWERPC_BRANCH_CONDITIONAL_TO_LINK_SECONDARY_OPCODE: u32 = 16;
const POWERPC_MOVE_FROM_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE: u32 = 339;
const POWERPC_MOVE_TO_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE: u32 = 467;
const POWERPC_UNCONDITIONAL_BRANCH_OPTIONS: u32 = 20;
const POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX: u32 = 8;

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
        let instruction_word = memory_access.read_u32(current_instruction_address)?;
        execute_broadway_instruction_word(execution_state, current_instruction_address, instruction_word, memory_access)?;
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
        POWERPC_PRIMARY_OPCODE_ADDI => execute_add_immediate(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_ADDIS => execute_add_immediate_shifted(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_BRANCH_IMMEDIATE => execute_branch_immediate(execution_state, current_instruction_address, instruction_word),
        POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_TO_REGISTER => {
            execute_branch_conditional_to_register(execution_state, current_instruction_address, instruction_word)
        }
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

fn execute_extended_opcode(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let secondary_opcode = (instruction_word >> 1) & 0x3FF;
    match secondary_opcode {
        POWERPC_MOVE_FROM_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE => {
            execute_move_from_special_purpose_register(execution_state, current_instruction_address, instruction_word)
        }
        POWERPC_MOVE_TO_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE => {
            execute_move_to_special_purpose_register(execution_state, current_instruction_address, instruction_word)
        }
        _ => Err(DolrusError::new(format!(
            "broadway interpreter does not yet implement extended opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        ))),
    }
}

fn execute_add_immediate(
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

fn execute_add_immediate_shifted(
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

fn execute_branch_immediate(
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

fn execute_branch_conditional_to_register(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let secondary_opcode = (instruction_word >> 1) & 0x3FF;
    if secondary_opcode != POWERPC_BRANCH_CONDITIONAL_TO_LINK_SECONDARY_OPCODE {
        return Err(DolrusError::new(format!(
            "broadway interpreter does not yet implement register branch opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        )));
    }

    let branch_options = (instruction_word >> 21) & 0x1F;
    let branch_condition_bit_index = (instruction_word >> 16) & 0x1F;
    if branch_options != POWERPC_UNCONDITIONAL_BRANCH_OPTIONS || branch_condition_bit_index != 0 {
        return Err(DolrusError::new(format!(
            "broadway interpreter only supports unconditional branch-to-link instructions today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
        )));
    }

    let branch_target_address = execution_state.link_register() & !0x3;
    let next_instruction_address = current_instruction_address.wrapping_add(4);
    if instruction_word & 1 != 0 {
        execution_state.set_link_register(next_instruction_address);
    }
    execution_state.set_program_counter(branch_target_address);
    Ok(())
}

fn execute_or_immediate(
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

fn execute_or_immediate_shifted(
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

fn execute_move_from_special_purpose_register(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let target_register_index = decode_target_register_index(instruction_word);
    let special_purpose_register_index = decode_special_purpose_register_index(instruction_word);
    let special_purpose_register_value = match special_purpose_register_index {
        POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.link_register(),
        _ => {
            return Err(DolrusError::new(format!(
                "broadway interpreter only supports link-register special-purpose register moves today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
            )));
        }
    };

    execution_state.set_general_purpose_register(target_register_index, special_purpose_register_value)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_move_to_special_purpose_register(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<(), DolrusError> {
    let source_register_index = decode_source_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let special_purpose_register_index = decode_special_purpose_register_index(instruction_word);
    match special_purpose_register_index {
        POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX => execution_state.set_link_register(source_register_value),
        _ => {
            return Err(DolrusError::new(format!(
                "broadway interpreter only supports link-register special-purpose register moves today but received opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X}"
            )));
        }
    }

    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_load_word_and_zero<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let target_register_index = decode_target_register_index(instruction_word);
    let effective_address = decode_effective_address(execution_state, instruction_word)?;
    let loaded_word = memory_access.read_u32(effective_address)?;

    execution_state.set_general_purpose_register(target_register_index, loaded_word)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_store_word<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let source_register_index = decode_target_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let effective_address = decode_effective_address(execution_state, instruction_word)?;

    memory_access.write_u32(effective_address, source_register_value)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_load_byte_and_zero<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let target_register_index = decode_target_register_index(instruction_word);
    let effective_address = decode_effective_address(execution_state, instruction_word)?;
    let loaded_byte = memory_access.read_u8(effective_address)?;

    execution_state.set_general_purpose_register(target_register_index, u32::from(loaded_byte))?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_store_byte<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let source_register_index = decode_target_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let effective_address = decode_effective_address(execution_state, instruction_word)?;

    memory_access.write_u8(effective_address, source_register_value as u8)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_load_byte_and_zero_with_update<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let target_register_index = decode_target_register_index(instruction_word);
    let base_register_index = decode_load_update_base_register_index("lbzu", target_register_index, current_instruction_address, instruction_word)?;
    let effective_address = decode_effective_address(execution_state, instruction_word)?;
    let loaded_byte = memory_access.read_u8(effective_address)?;

    execution_state.set_general_purpose_register(target_register_index, u32::from(loaded_byte))?;
    execution_state.set_general_purpose_register(base_register_index, effective_address)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_store_byte_with_update<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let source_register_index = decode_target_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let base_register_index = decode_update_base_register_index(instruction_word, current_instruction_address, instruction_word)?;
    let effective_address = decode_effective_address(execution_state, instruction_word)?;

    memory_access.write_u8(effective_address, source_register_value as u8)?;
    execution_state.set_general_purpose_register(base_register_index, effective_address)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_load_halfword_and_zero<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let target_register_index = decode_target_register_index(instruction_word);
    let effective_address = decode_effective_address(execution_state, instruction_word)?;
    let loaded_halfword = memory_access.read_u16(effective_address)?;

    execution_state.set_general_purpose_register(target_register_index, u32::from(loaded_halfword))?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_store_halfword<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let source_register_index = decode_target_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let effective_address = decode_effective_address(execution_state, instruction_word)?;

    memory_access.write_u16(effective_address, source_register_value as u16)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_load_halfword_and_zero_with_update<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let target_register_index = decode_target_register_index(instruction_word);
    let base_register_index = decode_load_update_base_register_index("lhzu", target_register_index, current_instruction_address, instruction_word)?;
    let effective_address = decode_effective_address(execution_state, instruction_word)?;
    let loaded_halfword = memory_access.read_u16(effective_address)?;

    execution_state.set_general_purpose_register(target_register_index, u32::from(loaded_halfword))?;
    execution_state.set_general_purpose_register(base_register_index, effective_address)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_store_halfword_with_update<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let source_register_index = decode_target_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let base_register_index = decode_update_base_register_index(instruction_word, current_instruction_address, instruction_word)?;
    let effective_address = decode_effective_address(execution_state, instruction_word)?;

    memory_access.write_u16(effective_address, source_register_value as u16)?;
    execution_state.set_general_purpose_register(base_register_index, effective_address)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn execute_load_word_and_zero_with_update<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let target_register_index = decode_target_register_index(instruction_word);
    let base_register_index = decode_load_update_base_register_index("lwzu", target_register_index, current_instruction_address, instruction_word)?;
    let effective_address = decode_effective_address(execution_state, instruction_word)?;
    let loaded_word = memory_access.read_u32(effective_address)?;

    execution_state.set_general_purpose_register(target_register_index, loaded_word)?;
    execution_state.set_general_purpose_register(base_register_index, effective_address)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn decode_load_update_base_register_index(
    opcode_name: &str,
    target_register_index: usize,
    current_instruction_address: u32,
    instruction_word: u32,
) -> Result<usize, DolrusError> {
    let base_register_index = decode_update_base_register_index(instruction_word, current_instruction_address, instruction_word)?;
    if target_register_index == base_register_index {
        return Err(DolrusError::new(format!(
            "broadway interpreter cannot execute {opcode_name} opcode 0x{instruction_word:08X} at 0x{current_instruction_address:08X} because the target register r{target_register_index} matches the update base register"
        )));
    }

    Ok(base_register_index)
}

fn execute_store_word_with_update<MemoryAccess>(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    instruction_word: u32,
    memory_access: &mut MemoryAccess,
) -> Result<(), DolrusError>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    let source_register_index = decode_target_register_index(instruction_word);
    let source_register_value = execution_state.general_purpose_register(source_register_index)?;
    let base_register_index = decode_update_base_register_index(instruction_word, current_instruction_address, instruction_word)?;
    let effective_address = decode_effective_address(execution_state, instruction_word)?;

    memory_access.write_u32(effective_address, source_register_value)?;
    execution_state.set_general_purpose_register(base_register_index, effective_address)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

fn decode_destination_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 21) & 0x1F) as usize
}

fn decode_target_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 21) & 0x1F) as usize
}

fn decode_source_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 21) & 0x1F) as usize
}

fn decode_base_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 16) & 0x1F) as usize
}

fn decode_special_purpose_register_index(instruction_word: u32) -> u32 {
    (((instruction_word >> 11) & 0x1F) << 5) | ((instruction_word >> 16) & 0x1F)
}

fn decode_update_base_register_index(
    instruction_word: u32,
    current_instruction_address: u32,
    full_instruction_word: u32,
) -> Result<usize, DolrusError> {
    let base_register_index = decode_base_register_index(instruction_word);
    if base_register_index == 0 {
        return Err(DolrusError::new(format!(
            "broadway interpreter cannot execute update-form load/store opcode 0x{full_instruction_word:08X} at 0x{current_instruction_address:08X} because r0 cannot be used as the update base register"
        )));
    }

    Ok(base_register_index)
}

fn decode_signed_immediate(instruction_word: u32) -> i32 {
    (instruction_word as i16) as i32
}

fn decode_effective_address(
    execution_state: &BroadwayExecutionState,
    instruction_word: u32,
) -> Result<u32, DolrusError> {
    let base_register_index = decode_base_register_index(instruction_word);
    let base_register_value = if base_register_index == 0 {
        0
    } else {
        execution_state.general_purpose_register(base_register_index)?
    };

    Ok(base_register_value.wrapping_add_signed(decode_signed_immediate(instruction_word)))
}

fn decode_branch_immediate_offset(instruction_word: u32) -> i32 {
    ((instruction_word & 0x03FF_FFFC) as i32) << 6 >> 6
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::BTreeMap};

    use common_errors::DolrusError;
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};
    use emulation_powerpc_interpreter::{InterpreterStepBudget, InterpreterStopReason, PowerPcInterpreterRunOutcome};

    use crate::{BroadwayExecutionState, BroadwayMemoryAccess, execute_broadway_instructions};

    #[test]
    fn exhausts_the_budget_without_touching_state_when_zero_instructions_are_requested() {
        let original_execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0x8000_3200,
            0x8000_3100,
        );
        let mut execution_state = original_execution_state.clone();
        let mut memory_access = TestBroadwayMemoryAccess::default();

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(0), &mut memory_access).unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(0, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state, original_execution_state);
    }

    #[test]
    fn executes_relative_branch_immediate_and_records_link_register_when_requested() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_branch_immediate_instruction(0x20, false, true))]);

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.program_counter(), 0x8000_3120);
        assert_eq!(execution_state.link_register(), 0x8000_3104);
    }

    #[test]
    fn executes_add_immediate_with_zero_base_and_signed_immediates() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_add_immediate_instruction(5, 0, -4))]);

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.general_purpose_register(5).unwrap(), 0xFFFF_FFFC);
        assert_eq!(execution_state.program_counter(), 0x8000_3104);
        assert_eq!(execution_state.link_register(), 0);
    }

    #[test]
    fn executes_addis_ori_and_oris_sequences_while_advancing_the_program_counter() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
            (0x8000_3100, encode_addis_instruction(1, 0, 0x816F_u16 as i16)),
            (0x8000_3104, encode_or_immediate_instruction(1, 1, 0xFFF0)),
            (0x8000_3108, encode_add_immediate_instruction(3, 1, 0x10)),
            (0x8000_310C, encode_or_immediate_shifted_instruction(3, 4, 0x0001)),
            (0x8000_3110, encode_or_immediate_instruction(4, 4, 0x2345)),
        ]);

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(5), &mut memory_access).unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(5, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
        assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8170_0000);
        assert_eq!(execution_state.general_purpose_register(4).unwrap(), 0x8171_2345);
        assert_eq!(execution_state.program_counter(), 0x8000_3114);
        assert_eq!(execution_state.link_register(), 0);
    }

    #[test]
    fn executes_link_register_special_purpose_moves_through_general_purpose_registers() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            {
                let mut general_purpose_registers = [0; 32];
                general_purpose_registers[4] = 0x9000_0001;
                general_purpose_registers
            },
            0x8123_4567,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
            (
                0x8000_3100,
                encode_move_from_special_purpose_register_instruction(12, super::POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
            ),
            (
                0x8000_3104,
                encode_move_to_special_purpose_register_instruction(4, super::POWERPC_LINK_REGISTER_SPECIAL_PURPOSE_REGISTER_INDEX),
            ),
        ]);

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.general_purpose_register(12).unwrap(), 0x8123_4567);
        assert_eq!(execution_state.link_register(), 0x9000_0001);
        assert_eq!(execution_state.program_counter(), 0x8000_3108);
    }

    #[test]
    fn executes_absolute_branch_immediate_targets() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_branch_immediate_instruction(0x0000_1240, true, false))]);

        execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

        assert_eq!(execution_state.program_counter(), 0x0000_1240);
        assert_eq!(execution_state.link_register(), 0);
    }

    #[test]
    fn executes_unconditional_branch_to_link_register_and_clears_the_alignment_bits() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0x8123_4567,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, 0x4E80_0020)]);

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(1, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.program_counter(), 0x8123_4564);
        assert_eq!(execution_state.link_register(), 0x8123_4567);
    }

    #[test]
    fn rejects_conditional_branch_to_link_until_condition_register_support_exists() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0x8123_4560,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, 0x4C82_0020)]);

        let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

        assert_eq!(
            execution_error.message(),
            "broadway interpreter only supports unconditional branch-to-link instructions today but received opcode 0x4C820020 at 0x80003100"
        );
    }

    #[test]
    fn rejects_non_link_register_special_purpose_moves_until_more_sprs_are_modeled() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_move_from_special_purpose_register_instruction(4, 9))]);

        let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

        assert_eq!(
            execution_error.message(),
            "broadway interpreter only supports link-register special-purpose register moves today but received opcode 0x7C8902A6 at 0x80003100"
        );
    }

    #[test]
    fn rejects_unsupported_opcodes_with_the_current_instruction_address() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, 0x1011_1213)]);

        let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

        assert_eq!(
            execution_error.message(),
            "broadway interpreter does not yet implement opcode 0x10111213 at 0x80003100"
        );
    }

    #[test]
    fn executes_store_and_load_word_sequences_through_the_memory_access_surface() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            {
                let mut general_purpose_registers = [0; 32];
                general_purpose_registers[4] = 0x8171_2345;
                general_purpose_registers[6] = 0x8000_3200;
                general_purpose_registers
            },
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
            (0x8000_3100, encode_store_word_instruction(4, 6, 0)),
            (0x8000_3104, encode_load_word_and_zero_instruction(7, 6, 0)),
            (0x8000_3200, 0x2021_2223),
        ]);

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.general_purpose_register(7).unwrap(), 0x8171_2345);
        assert_eq!(execution_state.program_counter(), 0x8000_3108);
        assert_eq!(memory_access.read_word(0x8000_3200).unwrap(), 0x8171_2345);
        assert_eq!(memory_access.writes(), &[(0x8000_3200, 0x8171_2345)]);
    }

    #[test]
    fn executes_store_and_load_byte_sequences_through_the_memory_access_surface() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            {
                let mut general_purpose_registers = [0; 32];
                general_purpose_registers[4] = 0xFFFF_FFA5;
                general_purpose_registers[6] = 0x8000_3200;
                general_purpose_registers
            },
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
            (0x8000_3100, encode_store_byte_instruction(4, 6, 1)),
            (0x8000_3104, encode_load_byte_and_zero_instruction(7, 6, 1)),
            (0x8000_3200, 0x1020_3040),
        ]);

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.general_purpose_register(7).unwrap(), 0x0000_00A5);
        assert_eq!(execution_state.program_counter(), 0x8000_3108);
        assert_eq!(memory_access.read_byte(0x8000_3201).unwrap(), 0xA5);
        assert_eq!(memory_access.read_word(0x8000_3200).unwrap(), 0x10A5_3040);
        assert_eq!(memory_access.byte_writes(), &[(0x8000_3201, 0xA5)]);
    }

    #[test]
    fn executes_store_and_load_halfword_sequences_through_the_memory_access_surface() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            {
                let mut general_purpose_registers = [0; 32];
                general_purpose_registers[4] = 0x1234_EF01;
                general_purpose_registers[6] = 0x8000_3200;
                general_purpose_registers
            },
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
            (0x8000_3100, encode_store_halfword_instruction(4, 6, 2)),
            (0x8000_3104, encode_load_halfword_and_zero_instruction(7, 6, 2)),
            (0x8000_3200, 0x1020_3040),
        ]);

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.general_purpose_register(7).unwrap(), 0x0000_EF01);
        assert_eq!(execution_state.program_counter(), 0x8000_3108);
        assert_eq!(memory_access.read_halfword(0x8000_3202).unwrap(), 0xEF01);
        assert_eq!(memory_access.read_word(0x8000_3200).unwrap(), 0x1020_EF01);
        assert_eq!(memory_access.halfword_writes(), &[(0x8000_3202, 0xEF01)]);
    }

    #[test]
    fn executes_store_and_load_word_update_sequences_while_mutating_the_base_registers() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            {
                let mut general_purpose_registers = [0; 32];
                general_purpose_registers[4] = 0x8171_2345;
                general_purpose_registers[6] = 0x8000_31FC;
                general_purpose_registers[8] = 0x8000_31FC;
                general_purpose_registers
            },
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
            (0x8000_3100, encode_store_word_update_instruction(4, 6, 4)),
            (0x8000_3104, encode_load_word_and_zero_update_instruction(7, 8, 4)),
        ]);

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(2), &mut memory_access).unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(2, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.general_purpose_register(6).unwrap(), 0x8000_3200);
        assert_eq!(execution_state.general_purpose_register(7).unwrap(), 0x8171_2345);
        assert_eq!(execution_state.general_purpose_register(8).unwrap(), 0x8000_3200);
        assert_eq!(execution_state.program_counter(), 0x8000_3108);
        assert_eq!(memory_access.read_word(0x8000_3200).unwrap(), 0x8171_2345);
        assert_eq!(memory_access.writes(), &[(0x8000_3200, 0x8171_2345)]);
    }

    #[test]
    fn executes_update_form_byte_and_halfword_sequences_while_mutating_the_base_registers() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            {
                let mut general_purpose_registers = [0; 32];
                general_purpose_registers[4] = 0x1234_A5EF;
                general_purpose_registers[6] = 0x8000_31FC;
                general_purpose_registers[8] = 0x8000_31FE;
                general_purpose_registers[10] = 0x8000_3201;
                general_purpose_registers
            },
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([
            (0x8000_3100, encode_store_byte_update_instruction(4, 6, 5)),
            (0x8000_3104, encode_load_byte_and_zero_update_instruction(7, 10, 0)),
            (0x8000_3108, encode_store_halfword_update_instruction(4, 8, 4)),
            (0x8000_310C, encode_load_halfword_and_zero_update_instruction(9, 6, 1)),
            (0x8000_3200, 0x1020_3040),
            (0x8000_3204, 0x5060_7080),
        ]);

        let run_outcome = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(4), &mut memory_access).unwrap();

        assert_eq!(run_outcome, PowerPcInterpreterRunOutcome::new(4, InterpreterStopReason::BudgetExhausted));
        assert_eq!(execution_state.general_purpose_register(6).unwrap(), 0x8000_3202);
        assert_eq!(execution_state.general_purpose_register(7).unwrap(), 0x0000_00EF);
        assert_eq!(execution_state.general_purpose_register(8).unwrap(), 0x8000_3202);
        assert_eq!(execution_state.general_purpose_register(9).unwrap(), 0x0000_A5EF);
        assert_eq!(execution_state.general_purpose_register(10).unwrap(), 0x8000_3201);
        assert_eq!(execution_state.program_counter(), 0x8000_3110);
        assert_eq!(memory_access.read_byte(0x8000_3201).unwrap(), 0xEF);
        assert_eq!(memory_access.read_halfword(0x8000_3202).unwrap(), 0xA5EF);
        assert_eq!(memory_access.byte_writes(), &[(0x8000_3201, 0xEF)]);
        assert_eq!(memory_access.halfword_writes(), &[(0x8000_3202, 0xA5EF)]);
    }

    #[test]
    fn rejects_update_form_word_accesses_that_use_r0_as_the_base_register() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            [0; 32],
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_store_word_update_instruction(4, 0, 4))]);

        let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

        assert_eq!(
            execution_error.message(),
            "broadway interpreter cannot execute update-form load/store opcode 0x94800004 at 0x80003100 because r0 cannot be used as the update base register"
        );
    }

    #[test]
    fn rejects_lwzu_when_the_target_and_base_registers_match() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            {
                let mut general_purpose_registers = [0; 32];
                general_purpose_registers[7] = 0x8000_31FC;
                general_purpose_registers
            },
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_load_word_and_zero_update_instruction(7, 7, 4))]);

        let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

        assert_eq!(
            execution_error.message(),
            "broadway interpreter cannot execute lwzu opcode 0x84E70004 at 0x80003100 because the target register r7 matches the update base register"
        );
    }

    #[test]
    fn rejects_lbzu_when_the_target_and_base_registers_match() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            {
                let mut general_purpose_registers = [0; 32];
                general_purpose_registers[7] = 0x8000_31FC;
                general_purpose_registers
            },
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_load_byte_and_zero_update_instruction(7, 7, 4))]);

        let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

        assert_eq!(
            execution_error.message(),
            "broadway interpreter cannot execute lbzu opcode 0x8CE70004 at 0x80003100 because the target register r7 matches the update base register"
        );
    }

    #[test]
    fn rejects_lhzu_when_the_target_and_base_registers_match() {
        let mut execution_state = BroadwayExecutionState::new(
            MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            {
                let mut general_purpose_registers = [0; 32];
                general_purpose_registers[7] = 0x8000_31FC;
                general_purpose_registers
            },
            0,
            0x8000_3100,
        );
        let mut memory_access = TestBroadwayMemoryAccess::with_word_entries([(0x8000_3100, encode_load_halfword_and_zero_update_instruction(7, 7, 4))]);

        let execution_error = execute_broadway_instructions(&mut execution_state, InterpreterStepBudget::new(1), &mut memory_access).unwrap_err();

        assert_eq!(
            execution_error.message(),
            "broadway interpreter cannot execute lhzu opcode 0xA4E70004 at 0x80003100 because the target register r7 matches the update base register"
        );
    }

    fn encode_branch_immediate_instruction(
        branch_target_offset: i32,
        absolute_addressing: bool,
        link: bool,
    ) -> u32 {
        assert_eq!(branch_target_offset & 0x3, 0);

        (super::POWERPC_PRIMARY_OPCODE_BRANCH_IMMEDIATE << 26)
            | ((branch_target_offset as u32) & 0x03FF_FFFC)
            | (u32::from(absolute_addressing) << 1)
            | u32::from(link)
    }

    fn encode_add_immediate_instruction(
        destination_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_ADDI << 26) | (destination_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_addis_instruction(
        destination_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_ADDIS << 26) | (destination_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_or_immediate_instruction(
        source_register_index: u32,
        destination_register_index: u32,
        immediate_value: u16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_ORI << 26) | (source_register_index << 21) | (destination_register_index << 16) | u32::from(immediate_value)
    }

    fn encode_or_immediate_shifted_instruction(
        source_register_index: u32,
        destination_register_index: u32,
        immediate_value: u16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_ORIS << 26) | (source_register_index << 21) | (destination_register_index << 16) | u32::from(immediate_value)
    }

    fn encode_move_from_special_purpose_register_instruction(
        target_register_index: u32,
        special_purpose_register_index: u32,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_EXTENDED << 26)
            | (target_register_index << 21)
            | encode_special_purpose_register_field(special_purpose_register_index)
            | (super::POWERPC_MOVE_FROM_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE << 1)
    }

    fn encode_move_to_special_purpose_register_instruction(
        source_register_index: u32,
        special_purpose_register_index: u32,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_EXTENDED << 26)
            | (source_register_index << 21)
            | encode_special_purpose_register_field(special_purpose_register_index)
            | (super::POWERPC_MOVE_TO_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE << 1)
    }

    fn encode_load_word_and_zero_instruction(
        target_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_LWZ << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_load_byte_and_zero_instruction(
        target_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_LBZ << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_load_byte_and_zero_update_instruction(
        target_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_LBZU << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_load_halfword_and_zero_instruction(
        target_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_LHZ << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_load_halfword_and_zero_update_instruction(
        target_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_LHZU << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_load_word_and_zero_update_instruction(
        target_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_LWZU << 26) | (target_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_store_word_instruction(
        source_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_STW << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_store_byte_instruction(
        source_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_STB << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_store_byte_update_instruction(
        source_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_STBU << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_store_halfword_instruction(
        source_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_STH << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_store_halfword_update_instruction(
        source_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_STHU << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_store_word_update_instruction(
        source_register_index: u32,
        base_register_index: u32,
        immediate_value: i16,
    ) -> u32 {
        (super::POWERPC_PRIMARY_OPCODE_STWU << 26) | (source_register_index << 21) | (base_register_index << 16) | u32::from(immediate_value as u16)
    }

    fn encode_special_purpose_register_field(special_purpose_register_index: u32) -> u32 {
        ((special_purpose_register_index & 0x1F) << 16) | (((special_purpose_register_index >> 5) & 0x1F) << 11)
    }

    #[derive(Default)]
    struct TestBroadwayMemoryAccess {
        bytes_by_address: RefCell<BTreeMap<u32, u8>>,
        writes: Vec<(u32, u32)>,
        byte_writes: Vec<(u32, u8)>,
        halfword_writes: Vec<(u32, u16)>,
    }

    impl TestBroadwayMemoryAccess {
        fn with_word_entries<const ENTRY_COUNT: usize>(entries: [(u32, u32); ENTRY_COUNT]) -> Self {
            let memory_access = Self::default();
            {
                let mut bytes_by_address = memory_access.bytes_by_address.borrow_mut();
                for (address, value) in entries {
                    insert_big_endian_bytes(&mut bytes_by_address, address, &value.to_be_bytes());
                }
            }

            memory_access
        }

        fn read_word(
            &self,
            address: u32,
        ) -> Result<u32, DolrusError> {
            let read_bytes = read_big_endian_bytes::<4>(&self.bytes_by_address.borrow(), address)?;
            Ok(u32::from_be_bytes(read_bytes))
        }

        fn read_halfword(
            &self,
            address: u32,
        ) -> Result<u16, DolrusError> {
            let read_bytes = read_big_endian_bytes::<2>(&self.bytes_by_address.borrow(), address)?;
            Ok(u16::from_be_bytes(read_bytes))
        }

        fn read_byte(
            &self,
            address: u32,
        ) -> Result<u8, DolrusError> {
            self.bytes_by_address
                .borrow()
                .get(&address)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("unexpected broadway memory read at 0x{address:08X}")))
        }

        fn writes(&self) -> &[(u32, u32)] {
            &self.writes
        }

        fn byte_writes(&self) -> &[(u32, u8)] {
            &self.byte_writes
        }

        fn halfword_writes(&self) -> &[(u32, u16)] {
            &self.halfword_writes
        }
    }

    impl BroadwayMemoryAccess for TestBroadwayMemoryAccess {
        fn read_u8(
            &mut self,
            address: u32,
        ) -> Result<u8, DolrusError> {
            self.read_byte(address)
        }

        fn read_u16(
            &mut self,
            address: u32,
        ) -> Result<u16, DolrusError> {
            self.read_halfword(address)
        }

        fn read_u32(
            &mut self,
            address: u32,
        ) -> Result<u32, DolrusError> {
            self.read_word(address)
        }

        fn write_u8(
            &mut self,
            address: u32,
            value: u8,
        ) -> Result<(), DolrusError> {
            self.bytes_by_address.borrow_mut().insert(address, value);
            self.byte_writes.push((address, value));
            Ok(())
        }

        fn write_u16(
            &mut self,
            address: u32,
            value: u16,
        ) -> Result<(), DolrusError> {
            insert_big_endian_bytes(&mut self.bytes_by_address.borrow_mut(), address, &value.to_be_bytes());
            self.halfword_writes.push((address, value));
            Ok(())
        }

        fn write_u32(
            &mut self,
            address: u32,
            value: u32,
        ) -> Result<(), DolrusError> {
            insert_big_endian_bytes(&mut self.bytes_by_address.borrow_mut(), address, &value.to_be_bytes());
            self.writes.push((address, value));
            Ok(())
        }
    }

    fn insert_big_endian_bytes(
        bytes_by_address: &mut BTreeMap<u32, u8>,
        address: u32,
        bytes: &[u8],
    ) {
        for (byte_offset, byte_value) in bytes.iter().enumerate() {
            bytes_by_address.insert(address + (byte_offset as u32), *byte_value);
        }
    }

    fn read_big_endian_bytes<const BYTE_COUNT: usize>(
        bytes_by_address: &BTreeMap<u32, u8>,
        address: u32,
    ) -> Result<[u8; BYTE_COUNT], DolrusError> {
        let mut read_bytes = [0; BYTE_COUNT];
        for (byte_offset, destination_byte) in read_bytes.iter_mut().enumerate() {
            *destination_byte = bytes_by_address
                .get(&(address + (byte_offset as u32)))
                .copied()
                .ok_or_else(|| DolrusError::new(format!("unexpected broadway memory read at 0x{address:08X}")))?;
        }

        Ok(read_bytes)
    }
}
