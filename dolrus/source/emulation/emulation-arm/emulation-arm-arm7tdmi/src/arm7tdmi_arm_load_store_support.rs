use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::prepare_program_counter_for_control_transfer;

use crate::arm7tdmi_arm_load_store_execution_outcome::Arm7tdmiArmLoadStoreExecutionOutcome;

const ARM_CONTROL_TRANSFER_TARGET_MASK: u32 = 0xFFFF_FFFE;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ResolvedArm7tdmiArmLoadStore {
    pub address: u32,
    pub base_register_index: usize,
    pub base_writeback_value: Option<u32>,
}

pub(crate) fn resolve_arm7tdmi_arm_load_store(
    register_file: &ArmRegisterFile,
    base_register_index: usize,
    add_offset: bool,
    pre_index: bool,
    writeback: bool,
    offset_value: u32,
) -> Result<ResolvedArm7tdmiArmLoadStore, DolrusError> {
    let base_address = register_file.read_register(base_register_index)?;
    let indexed_address = if add_offset {
        base_address.wrapping_add(offset_value)
    } else {
        base_address.wrapping_sub(offset_value)
    };
    let address = if pre_index { indexed_address } else { base_address };
    let base_writeback_value = if writeback { Some(indexed_address) } else { None };

    Ok(ResolvedArm7tdmiArmLoadStore {
        address,
        base_register_index,
        base_writeback_value,
    })
}

pub(crate) fn apply_arm7tdmi_arm_load_result(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    loaded_value: u32,
    resolved_load_store: ResolvedArm7tdmiArmLoadStore,
) -> Result<Arm7tdmiArmLoadStoreExecutionOutcome, DolrusError> {
    if let Some(base_writeback_value) = resolved_load_store.base_writeback_value {
        apply_arm7tdmi_arm_base_writeback(register_file, resolved_load_store.base_register_index, base_writeback_value)?;
    }

    if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        let target_instruction_address = loaded_value & ARM_CONTROL_TRANSFER_TARGET_MASK;
        prepare_program_counter_for_control_transfer(register_file, target_instruction_address, ArmExecutionMode::Arm)?;

        return Ok(match resolved_load_store.base_writeback_value {
            Some(base_writeback_value) => Arm7tdmiArmLoadStoreExecutionOutcome::LoadProgramCounterWithWriteback {
                target_instruction_address,
                base_register_index: resolved_load_store.base_register_index,
                base_value: base_writeback_value,
            },
            None => Arm7tdmiArmLoadStoreExecutionOutcome::LoadProgramCounter { target_instruction_address },
        });
    }

    register_file.write_register(destination_register_index, loaded_value)?;
    Ok(match resolved_load_store.base_writeback_value {
        Some(base_writeback_value) => Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegisterWithWriteback {
            register_index: destination_register_index,
            value: loaded_value,
            base_register_index: resolved_load_store.base_register_index,
            base_value: base_writeback_value,
        },
        None => Arm7tdmiArmLoadStoreExecutionOutcome::LoadRegister {
            register_index: destination_register_index,
            value: loaded_value,
        },
    })
}

pub(crate) fn resolve_arm7tdmi_arm_store_value(
    register_file: &ArmRegisterFile,
    source_register_index: usize,
) -> Result<u32, DolrusError> {
    let source_value = register_file.read_register(source_register_index)?;
    if source_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        return Ok(source_value.wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes()));
    }

    Ok(source_value)
}

pub(crate) fn finish_arm7tdmi_arm_store(
    register_file: &mut ArmRegisterFile,
    resolved_load_store: ResolvedArm7tdmiArmLoadStore,
) -> Result<Arm7tdmiArmLoadStoreExecutionOutcome, DolrusError> {
    if let Some(base_writeback_value) = resolved_load_store.base_writeback_value {
        apply_arm7tdmi_arm_base_writeback(register_file, resolved_load_store.base_register_index, base_writeback_value)?;
        return Ok(Arm7tdmiArmLoadStoreExecutionOutcome::StoreWithWriteback {
            base_register_index: resolved_load_store.base_register_index,
            value: base_writeback_value,
        });
    }

    Ok(Arm7tdmiArmLoadStoreExecutionOutcome::Store)
}

fn apply_arm7tdmi_arm_base_writeback(
    register_file: &mut ArmRegisterFile,
    base_register_index: usize,
    base_writeback_value: u32,
) -> Result<(), DolrusError> {
    if base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        let target_instruction_address = base_writeback_value & ARM_CONTROL_TRANSFER_TARGET_MASK;
        prepare_program_counter_for_control_transfer(register_file, target_instruction_address, ArmExecutionMode::Arm)?;
        return Ok(());
    }

    register_file.write_register(base_register_index, base_writeback_value)
}
