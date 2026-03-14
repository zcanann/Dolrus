use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmRegisterFile};

use crate::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

pub(crate) const ARM7TDMI_BLOCK_DATA_TRANSFER_PROGRAM_COUNTER_BIT: u16 = 1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX;
pub(crate) const ARM7TDMI_BLOCK_DATA_TRANSFER_TARGET_MASK: u32 = 0xFFFF_FFFE;

const ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES: u32 = 4;
const ARM7TDMI_BLOCK_DATA_TRANSFER_EMPTY_REGISTER_LIST_BYTES: u32 = 16 * ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES;
const ARM7TDMI_BLOCK_DATA_TRANSFER_ALIGNMENT_MASK: u32 = !0b11;

pub(crate) fn execute_arm7tdmi_block_data_transfer_load_words(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    register_list: u16,
    start_address: u32,
) -> Result<(), DolrusError> {
    if register_list == 0 {
        let loaded_value = memory.load(
            resolve_arm7tdmi_block_data_transfer_word_address(start_address),
            Arm7tdmiMemoryAccessWidth::Word,
        )?;
        register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, loaded_value)?;
        return Ok(());
    }

    let mut transfer_index = 0_u32;
    for register_index in 0..16 {
        if register_list & (1 << register_index) == 0 {
            continue;
        }

        let transfer_address = start_address.wrapping_add(transfer_index.wrapping_mul(ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES));
        let loaded_value = memory.load(
            resolve_arm7tdmi_block_data_transfer_word_address(transfer_address),
            Arm7tdmiMemoryAccessWidth::Word,
        )?;
        register_file.write_register(register_index, loaded_value)?;
        transfer_index += 1;
    }

    Ok(())
}

pub(crate) fn execute_arm7tdmi_block_data_transfer_store_words(
    register_file: &ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    register_list: u16,
    start_address: u32,
    resolve_store_value: impl Fn(&ArmRegisterFile, usize) -> Result<u32, DolrusError>,
) -> Result<(), DolrusError> {
    if register_list == 0 {
        memory.store(
            resolve_arm7tdmi_block_data_transfer_word_address(start_address),
            Arm7tdmiMemoryAccessWidth::Word,
            resolve_store_value(register_file, ARM_PROGRAM_COUNTER_REGISTER_INDEX)?,
        )?;
        return Ok(());
    }

    let mut transfer_index = 0_u32;
    for register_index in 0..16 {
        if register_list & (1 << register_index) == 0 {
            continue;
        }

        let transfer_address = start_address.wrapping_add(transfer_index.wrapping_mul(ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES));
        memory.store(
            resolve_arm7tdmi_block_data_transfer_word_address(transfer_address),
            Arm7tdmiMemoryAccessWidth::Word,
            resolve_store_value(register_file, register_index)?,
        )?;
        transfer_index += 1;
    }

    Ok(())
}

pub(crate) fn resolve_arm7tdmi_block_data_transfer_start_address(
    base_address: u32,
    register_list: u16,
    increment_address: bool,
    pre_index: bool,
) -> u32 {
    if increment_address {
        if pre_index {
            base_address.wrapping_add(ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES)
        } else {
            base_address
        }
    } else {
        let transferred_bytes = resolve_arm7tdmi_block_data_transfer_transferred_bytes(register_list);
        if pre_index {
            base_address.wrapping_sub(transferred_bytes)
        } else {
            base_address
                .wrapping_sub(transferred_bytes)
                .wrapping_add(ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES)
        }
    }
}

pub(crate) fn resolve_arm7tdmi_block_data_transfer_writeback_value(
    base_address: u32,
    register_list: u16,
    increment_address: bool,
) -> u32 {
    let transferred_bytes = resolve_arm7tdmi_block_data_transfer_transferred_bytes(register_list);
    if increment_address {
        base_address.wrapping_add(transferred_bytes)
    } else {
        base_address.wrapping_sub(transferred_bytes)
    }
}

fn resolve_arm7tdmi_block_data_transfer_word_address(address: u32) -> u32 {
    address & ARM7TDMI_BLOCK_DATA_TRANSFER_ALIGNMENT_MASK
}

fn resolve_arm7tdmi_block_data_transfer_transferred_bytes(register_list: u16) -> u32 {
    if register_list == 0 {
        ARM7TDMI_BLOCK_DATA_TRANSFER_EMPTY_REGISTER_LIST_BYTES
    } else {
        register_list
            .count_ones()
            .wrapping_mul(ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES)
    }
}
