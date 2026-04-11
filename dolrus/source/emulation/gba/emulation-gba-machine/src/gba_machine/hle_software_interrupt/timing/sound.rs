use common_errors::DolrusError;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::GbaIoRegisterBank;

use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiAccessSource;

const SOUND_DRIVER_GET_JUMP_LIST_ADDITIONAL_BIOS_INSTRUCTION_FETCH_COUNT: u32 = 16;
const SOUND_DRIVER_GET_JUMP_LIST_STACK_TRANSFER_WORD_COUNT: u32 = 7;
const SOUND_DRIVER_GET_JUMP_LIST_JUMP_TABLE_TRANSFER_WORD_COUNT: u32 = 8;
const SOUND_DRIVER_GET_JUMP_LIST_JUMP_TABLE_STORE_COUNT: u32 = 4;

pub(super) fn estimate_sound_driver_get_jump_list_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    stack_pointer: u32,
    destination_address: u32,
) -> Result<u32, DolrusError> {
    let mut cycle_count = super::estimate_fixed_hle_software_interrupt_return_cycle_count_for_state(register_bank, execution_mode, instruction_address)?;
    cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        super::checked_bios_instruction_fetch_cycle_count(
            register_bank,
            SOUND_DRIVER_GET_JUMP_LIST_ADDITIONAL_BIOS_INSTRUCTION_FETCH_COUNT,
            "SoundDriverGetJumpList",
        )?,
        "SoundDriverGetJumpList BIOS instruction fetches",
    )?;
    cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        super::bios_literal_load_cycle_count(register_bank),
        "SoundDriverGetJumpList BIOS literal load",
    )?;
    cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        super::block_transfer_body_cycle_count(
            register_bank,
            stack_pointer,
            GbaMachineArm7tdmiAccessSource::DataStore,
            SOUND_DRIVER_GET_JUMP_LIST_STACK_TRANSFER_WORD_COUNT,
        )?,
        "SoundDriverGetJumpList stack push",
    )?;
    cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        super::block_transfer_body_cycle_count(
            register_bank,
            stack_pointer,
            GbaMachineArm7tdmiAccessSource::DataLoad,
            SOUND_DRIVER_GET_JUMP_LIST_STACK_TRANSFER_WORD_COUNT,
        )?,
        "SoundDriverGetJumpList stack pop",
    )?;
    for store_index in 0..SOUND_DRIVER_GET_JUMP_LIST_JUMP_TABLE_STORE_COUNT {
        let store_address = destination_address
            .checked_add(store_index * SOUND_DRIVER_GET_JUMP_LIST_JUMP_TABLE_TRANSFER_WORD_COUNT * 4)
            .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt SoundDriverGetJumpList destination overflowed"))?;
        cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            super::block_transfer_body_cycle_count(
                register_bank,
                store_address,
                GbaMachineArm7tdmiAccessSource::DataStore,
                SOUND_DRIVER_GET_JUMP_LIST_JUMP_TABLE_TRANSFER_WORD_COUNT,
            )?,
            "SoundDriverGetJumpList jump-table store",
        )?;
    }

    Ok(cycle_count)
}
