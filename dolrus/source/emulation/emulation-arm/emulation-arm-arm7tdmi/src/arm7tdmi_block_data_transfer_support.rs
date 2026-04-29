use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmRegisterFile};

use crate::arm7tdmi_arm_block_data_transfer_opcode::Arm7tdmiArmBlockDataTransferRegisterWalkPlan;
use crate::arm7tdmi_thumb_block_data_transfer_opcode::Arm7tdmiThumbBlockDataTransferRegisterWalkPlan;
use crate::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

pub(crate) const ARM7TDMI_BLOCK_DATA_TRANSFER_PROGRAM_COUNTER_BIT: u16 = 1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX;
pub(crate) const ARM7TDMI_BLOCK_DATA_TRANSFER_TARGET_MASK: u32 = 0xFFFF_FFFE;

const ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES: u32 = 4;
const ARM7TDMI_BLOCK_DATA_TRANSFER_ALIGNMENT_MASK: u32 = !0b11;

pub(crate) fn execute_arm7tdmi_block_data_transfer_load_words_with_plan(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    register_walk_plan: Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
    start_address: u32,
) -> Result<(), DolrusError> {
    let mut transfer_address = resolve_arm7tdmi_block_data_transfer_word_address(start_address);
    for transfer_index in 0..register_walk_plan.register_count() {
        let register_index = register_walk_plan.register_index_at(transfer_index);
        let loaded_value = memory.load(transfer_address, Arm7tdmiMemoryAccessWidth::Word)?;
        register_file.write_register(register_index, loaded_value)?;
        transfer_address = transfer_address.wrapping_add(ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES);
    }

    Ok(())
}

pub(crate) fn execute_arm7tdmi_block_data_transfer_load_words_with_arm_plan(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    register_walk_plan: Arm7tdmiArmBlockDataTransferRegisterWalkPlan,
    start_address: u32,
) -> Result<(), DolrusError> {
    let mut transfer_address = resolve_arm7tdmi_block_data_transfer_word_address(start_address);
    for transfer_index in 0..register_walk_plan.register_count() {
        let register_index = register_walk_plan.register_index_at(transfer_index);
        let loaded_value = memory.load(transfer_address, Arm7tdmiMemoryAccessWidth::Word)?;
        register_file.write_register(register_index, loaded_value)?;
        transfer_address = transfer_address.wrapping_add(ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES);
    }

    Ok(())
}

pub(crate) fn execute_arm7tdmi_block_data_transfer_store_words_with_plan(
    register_file: &ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    register_walk_plan: Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
    start_address: u32,
    resolve_store_value: impl Fn(&ArmRegisterFile, usize) -> Result<u32, DolrusError>,
) -> Result<(), DolrusError> {
    let mut transfer_address = resolve_arm7tdmi_block_data_transfer_word_address(start_address);
    for transfer_index in 0..register_walk_plan.register_count() {
        let register_index = register_walk_plan.register_index_at(transfer_index);
        memory.store(
            transfer_address,
            Arm7tdmiMemoryAccessWidth::Word,
            resolve_store_value(register_file, register_index)?,
        )?;
        transfer_address = transfer_address.wrapping_add(ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES);
    }

    Ok(())
}

pub(crate) fn execute_arm7tdmi_block_data_transfer_store_words_with_arm_plan(
    register_file: &ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    register_walk_plan: Arm7tdmiArmBlockDataTransferRegisterWalkPlan,
    start_address: u32,
    resolve_store_value: impl Fn(&ArmRegisterFile, usize) -> Result<u32, DolrusError>,
) -> Result<(), DolrusError> {
    let mut transfer_address = resolve_arm7tdmi_block_data_transfer_word_address(start_address);
    for transfer_index in 0..register_walk_plan.register_count() {
        let register_index = register_walk_plan.register_index_at(transfer_index);
        memory.store(
            transfer_address,
            Arm7tdmiMemoryAccessWidth::Word,
            resolve_store_value(register_file, register_index)?,
        )?;
        transfer_address = transfer_address.wrapping_add(ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES);
    }

    Ok(())
}

pub(crate) fn execute_arm7tdmi_block_data_transfer_store_words_without_pc_adjustment_with_plan(
    register_file: &ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    register_walk_plan: Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
    start_address: u32,
) -> Result<(), DolrusError> {
    let mut transfer_address = resolve_arm7tdmi_block_data_transfer_word_address(start_address);
    for transfer_index in 0..register_walk_plan.register_count() {
        let register_index = register_walk_plan.register_index_at(transfer_index);
        memory.store(transfer_address, Arm7tdmiMemoryAccessWidth::Word, register_file.read_register(register_index)?)?;
        transfer_address = transfer_address.wrapping_add(ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES);
    }

    Ok(())
}

pub(crate) fn resolve_arm7tdmi_block_data_transfer_start_address_from_transferred_bytes(
    base_address: u32,
    transferred_bytes: u32,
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
        if pre_index {
            base_address.wrapping_sub(transferred_bytes)
        } else {
            base_address
                .wrapping_sub(transferred_bytes)
                .wrapping_add(ARM7TDMI_BLOCK_DATA_TRANSFER_WORD_BYTES)
        }
    }
}

pub(crate) fn resolve_arm7tdmi_block_data_transfer_writeback_value_from_transferred_bytes(
    base_address: u32,
    transferred_bytes: u32,
    increment_address: bool,
) -> u32 {
    if increment_address {
        base_address.wrapping_add(transferred_bytes)
    } else {
        base_address.wrapping_sub(transferred_bytes)
    }
}

fn resolve_arm7tdmi_block_data_transfer_word_address(address: u32) -> u32 {
    address & ARM7TDMI_BLOCK_DATA_TRANSFER_ALIGNMENT_MASK
}
