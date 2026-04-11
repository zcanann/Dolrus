use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::GbaIoRegisterBank;

use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiAccessSource;

const SOFT_RESET_ADDITIONAL_BIOS_INSTRUCTION_FETCH_COUNT: u32 = 78;
const SOFT_RESET_LITERAL_LOAD_COUNT: u32 = 3;
const SOFT_RESET_CLEAR_BLOCK_WORD_COUNT: u32 = 8;
const SOFT_RESET_CLEAR_BLOCK_COUNT: u32 = 16;
const SOFT_RESET_REENTRY_FLAG_ADDRESS: u32 = 0x03FF_FFFA;
const SOFT_RESET_CLEARED_IWRAM_REPRESENTATIVE_ADDRESS: u32 = 0x0300_7E00;

pub(super) fn estimate_soft_reset_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> Result<u32, DolrusError> {
    let mut cycle_count = super::estimate_fixed_hle_software_interrupt_return_cycle_count_for_state(register_bank, execution_mode, instruction_address)?;
    cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        super::checked_bios_instruction_fetch_cycle_count(register_bank, SOFT_RESET_ADDITIONAL_BIOS_INSTRUCTION_FETCH_COUNT, "SoftReset")?,
        "SoftReset BIOS instruction fetches",
    )?;
    cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        SOFT_RESET_LITERAL_LOAD_COUNT
            .checked_mul(super::bios_literal_load_cycle_count(register_bank))
            .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt SoftReset literal load cycle count overflowed"))?,
        "SoftReset BIOS literal loads",
    )?;
    cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        super::nonsequential_access_cycle_count(
            register_bank,
            SOFT_RESET_REENTRY_FLAG_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Byte,
            GbaMachineArm7tdmiAccessSource::DataLoad,
        ),
        "SoftReset reentry-flag load",
    )?;

    let clear_block_cycle_count = super::block_transfer_body_cycle_count(
        register_bank,
        SOFT_RESET_CLEARED_IWRAM_REPRESENTATIVE_ADDRESS,
        GbaMachineArm7tdmiAccessSource::DataStore,
        SOFT_RESET_CLEAR_BLOCK_WORD_COUNT,
    )?;
    cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        SOFT_RESET_CLEAR_BLOCK_COUNT
            .checked_mul(clear_block_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt SoftReset clear block cycle count overflowed"))?,
        "SoftReset internal RAM clear",
    )?;

    Ok(cycle_count)
}
