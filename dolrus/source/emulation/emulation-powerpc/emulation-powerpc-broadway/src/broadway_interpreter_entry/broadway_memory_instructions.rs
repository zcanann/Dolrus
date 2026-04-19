use common_errors::DolrusError;
use emulation_powerpc_interpreter::{
    PowerPcAddressTranslationError, execute_storage_exception_from_address_translation_fault, try_translate_data_read_effective_address,
    try_translate_data_write_effective_address,
};

use crate::{BroadwayExecutionState, BroadwayMemoryAccess};

use super::broadway_decoder::{decode_effective_address, decode_target_register_index, decode_update_base_register_index};

pub(super) fn execute_load_word_and_zero<MemoryAccess>(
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
    let Some(translated_address) = try_translate_data_read_address(execution_state, current_instruction_address, effective_address, memory_access)? else {
        return Ok(());
    };
    let loaded_word = memory_access.read_u32(translated_address)?;

    execution_state.set_general_purpose_register(target_register_index, loaded_word)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_store_word<MemoryAccess>(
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
    let Some(translated_address) = try_translate_data_write_address(execution_state, current_instruction_address, effective_address, memory_access)? else {
        return Ok(());
    };

    memory_access.write_u32(translated_address, source_register_value)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_load_byte_and_zero<MemoryAccess>(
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
    let Some(translated_address) = try_translate_data_read_address(execution_state, current_instruction_address, effective_address, memory_access)? else {
        return Ok(());
    };
    let loaded_byte = memory_access.read_u8(translated_address)?;

    execution_state.set_general_purpose_register(target_register_index, u32::from(loaded_byte))?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_store_byte<MemoryAccess>(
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
    let Some(translated_address) = try_translate_data_write_address(execution_state, current_instruction_address, effective_address, memory_access)? else {
        return Ok(());
    };

    memory_access.write_u8(translated_address, source_register_value as u8)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_load_byte_and_zero_with_update<MemoryAccess>(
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
    let Some(translated_address) = try_translate_data_read_address(execution_state, current_instruction_address, effective_address, memory_access)? else {
        return Ok(());
    };
    let loaded_byte = memory_access.read_u8(translated_address)?;

    execution_state.set_general_purpose_register(target_register_index, u32::from(loaded_byte))?;
    execution_state.set_general_purpose_register(base_register_index, effective_address)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_store_byte_with_update<MemoryAccess>(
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
    let Some(translated_address) = try_translate_data_write_address(execution_state, current_instruction_address, effective_address, memory_access)? else {
        return Ok(());
    };

    memory_access.write_u8(translated_address, source_register_value as u8)?;
    execution_state.set_general_purpose_register(base_register_index, effective_address)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_load_halfword_and_zero<MemoryAccess>(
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
    let Some(translated_address) = try_translate_data_read_address(execution_state, current_instruction_address, effective_address, memory_access)? else {
        return Ok(());
    };
    let loaded_halfword = memory_access.read_u16(translated_address)?;

    execution_state.set_general_purpose_register(target_register_index, u32::from(loaded_halfword))?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_store_halfword<MemoryAccess>(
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
    let Some(translated_address) = try_translate_data_write_address(execution_state, current_instruction_address, effective_address, memory_access)? else {
        return Ok(());
    };

    memory_access.write_u16(translated_address, source_register_value as u16)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_load_halfword_and_zero_with_update<MemoryAccess>(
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
    let Some(translated_address) = try_translate_data_read_address(execution_state, current_instruction_address, effective_address, memory_access)? else {
        return Ok(());
    };
    let loaded_halfword = memory_access.read_u16(translated_address)?;

    execution_state.set_general_purpose_register(target_register_index, u32::from(loaded_halfword))?;
    execution_state.set_general_purpose_register(base_register_index, effective_address)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_store_halfword_with_update<MemoryAccess>(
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
    let Some(translated_address) = try_translate_data_write_address(execution_state, current_instruction_address, effective_address, memory_access)? else {
        return Ok(());
    };

    memory_access.write_u16(translated_address, source_register_value as u16)?;
    execution_state.set_general_purpose_register(base_register_index, effective_address)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_load_word_and_zero_with_update<MemoryAccess>(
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
    let Some(translated_address) = try_translate_data_read_address(execution_state, current_instruction_address, effective_address, memory_access)? else {
        return Ok(());
    };
    let loaded_word = memory_access.read_u32(translated_address)?;

    execution_state.set_general_purpose_register(target_register_index, loaded_word)?;
    execution_state.set_general_purpose_register(base_register_index, effective_address)?;
    execution_state.set_program_counter(current_instruction_address.wrapping_add(4));
    Ok(())
}

pub(super) fn execute_store_word_with_update<MemoryAccess>(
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
    let Some(translated_address) = try_translate_data_write_address(execution_state, current_instruction_address, effective_address, memory_access)? else {
        return Ok(());
    };

    memory_access.write_u32(translated_address, source_register_value)?;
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

fn try_translate_data_read_address(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    effective_address: u32,
    memory_access: &mut impl BroadwayMemoryAccess,
) -> Result<Option<u32>, DolrusError> {
    match try_translate_data_read_effective_address(execution_state, effective_address, |address| {
        memory_access.read_address_translation_u32(address)
    }) {
        Ok(translated_address) => Ok(Some(translated_address)),
        Err(PowerPcAddressTranslationError::Fault(translation_fault)) => {
            execute_storage_exception_from_address_translation_fault(execution_state, current_instruction_address, translation_fault);
            Ok(None)
        }
        Err(PowerPcAddressTranslationError::Fatal(error)) => Err(error),
    }
}

fn try_translate_data_write_address(
    execution_state: &mut BroadwayExecutionState,
    current_instruction_address: u32,
    effective_address: u32,
    memory_access: &mut impl BroadwayMemoryAccess,
) -> Result<Option<u32>, DolrusError> {
    match try_translate_data_write_effective_address(execution_state, effective_address, |address| {
        memory_access.read_address_translation_u32(address)
    }) {
        Ok(translated_address) => Ok(Some(translated_address)),
        Err(PowerPcAddressTranslationError::Fault(translation_fault)) => {
            execute_storage_exception_from_address_translation_fault(execution_state, current_instruction_address, translation_fault);
            Ok(None)
        }
        Err(PowerPcAddressTranslationError::Fatal(error)) => Err(error),
    }
}
