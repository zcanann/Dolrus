use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::{GBA_IO_REGISTER_DISPCNT_OFFSET, GbaIoRegisterBank};

use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiAccessSource;

const REGISTER_RAM_RESET_WORK_RAM_WORD_COUNT: u32 = 0x0001_0000;
const REGISTER_RAM_RESET_INTERNAL_RAM_WORD_COUNT: u32 = 0x0000_1F80;
const REGISTER_RAM_RESET_PALETTE_RAM_WORD_COUNT: u32 = 0x0000_0100;
const REGISTER_RAM_RESET_VRAM_WORD_COUNT: u32 = 0x0000_6000;
const REGISTER_RAM_RESET_OAM_WORD_COUNT: u32 = 0x0000_0100;
const REGISTER_RAM_RESET_ALWAYS_IO_STORE_COUNT: u32 = 1;
const REGISTER_RAM_RESET_SERIAL_IO_STORE_COUNT: u32 = 9;
const REGISTER_RAM_RESET_SOUND_IO_STORE_COUNT: u32 = 22;
const REGISTER_RAM_RESET_DISPLAY_AND_SYSTEM_IO_STORE_COUNT: u32 = 76;
const GBA_EWRAM_REGION_REPRESENTATIVE_ADDRESS: u32 = 0x0200_0000;
const GBA_IWRAM_REGION_REPRESENTATIVE_ADDRESS: u32 = 0x0300_0000;
const GBA_PALETTE_RAM_REGION_REPRESENTATIVE_ADDRESS: u32 = 0x0500_0000;
const GBA_VRAM_REGION_REPRESENTATIVE_ADDRESS: u32 = 0x0600_0000;
const GBA_OAM_REGION_REPRESENTATIVE_ADDRESS: u32 = 0x0700_0000;

pub(super) fn estimate_register_ram_reset_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    reset_flags: u8,
) -> Result<u32, DolrusError> {
    let mut cycle_count = super::estimate_fixed_hle_software_interrupt_return_cycle_count_for_state(register_bank, execution_mode, instruction_address)?;
    cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        register_ram_reset_io_store_cycle_count(register_bank, REGISTER_RAM_RESET_ALWAYS_IO_STORE_COUNT)?,
        "RegisterRamReset mandatory display-control reset stores",
    )?;

    if GbaIoRegisterBank::register_ram_reset_clears_work_ram(reset_flags) {
        cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            super::block_transfer_body_cycle_count(
                register_bank,
                GBA_EWRAM_REGION_REPRESENTATIVE_ADDRESS,
                GbaMachineArm7tdmiAccessSource::DataStore,
                REGISTER_RAM_RESET_WORK_RAM_WORD_COUNT,
            )?,
            "RegisterRamReset work RAM clear",
        )?;
    }

    if GbaIoRegisterBank::register_ram_reset_clears_internal_ram(reset_flags) {
        cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            super::block_transfer_body_cycle_count(
                register_bank,
                GBA_IWRAM_REGION_REPRESENTATIVE_ADDRESS,
                GbaMachineArm7tdmiAccessSource::DataStore,
                REGISTER_RAM_RESET_INTERNAL_RAM_WORD_COUNT,
            )?,
            "RegisterRamReset internal RAM clear",
        )?;
    }

    if GbaIoRegisterBank::register_ram_reset_clears_palette_ram(reset_flags) {
        cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            super::block_transfer_body_cycle_count(
                register_bank,
                GBA_PALETTE_RAM_REGION_REPRESENTATIVE_ADDRESS,
                GbaMachineArm7tdmiAccessSource::DataStore,
                REGISTER_RAM_RESET_PALETTE_RAM_WORD_COUNT,
            )?,
            "RegisterRamReset palette RAM clear",
        )?;
    }

    if GbaIoRegisterBank::register_ram_reset_clears_vram(reset_flags) {
        cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            super::block_transfer_body_cycle_count(
                register_bank,
                GBA_VRAM_REGION_REPRESENTATIVE_ADDRESS,
                GbaMachineArm7tdmiAccessSource::DataStore,
                REGISTER_RAM_RESET_VRAM_WORD_COUNT,
            )?,
            "RegisterRamReset VRAM clear",
        )?;
    }

    if GbaIoRegisterBank::register_ram_reset_clears_oam(reset_flags) {
        cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            super::block_transfer_body_cycle_count(
                register_bank,
                GBA_OAM_REGION_REPRESENTATIVE_ADDRESS,
                GbaMachineArm7tdmiAccessSource::DataStore,
                REGISTER_RAM_RESET_OAM_WORD_COUNT,
            )?,
            "RegisterRamReset OAM clear",
        )?;
    }

    if GbaIoRegisterBank::register_ram_reset_resets_serial_state(reset_flags) {
        cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            register_ram_reset_io_store_cycle_count(register_bank, REGISTER_RAM_RESET_SERIAL_IO_STORE_COUNT)?,
            "RegisterRamReset serial register reset stores",
        )?;
    }

    if GbaIoRegisterBank::register_ram_reset_resets_sound_state(reset_flags) {
        cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            register_ram_reset_io_store_cycle_count(register_bank, REGISTER_RAM_RESET_SOUND_IO_STORE_COUNT)?,
            "RegisterRamReset sound register reset stores",
        )?;
    }

    if GbaIoRegisterBank::register_ram_reset_resets_display_and_system_state(reset_flags) {
        cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            register_ram_reset_io_store_cycle_count(register_bank, REGISTER_RAM_RESET_DISPLAY_AND_SYSTEM_IO_STORE_COUNT)?,
            "RegisterRamReset display and system register reset stores",
        )?;
    }

    Ok(cycle_count)
}

fn register_ram_reset_io_store_cycle_count(
    register_bank: &GbaIoRegisterBank,
    store_count: u32,
) -> Result<u32, DolrusError> {
    let io_store_cycle_count = super::nonsequential_access_cycle_count(
        register_bank,
        u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET),
        Arm7tdmiMemoryAccessWidth::Halfword,
        GbaMachineArm7tdmiAccessSource::DataStore,
    );

    store_count
        .checked_mul(io_store_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt RegisterRamReset IO store cycle count overflowed"))
}
