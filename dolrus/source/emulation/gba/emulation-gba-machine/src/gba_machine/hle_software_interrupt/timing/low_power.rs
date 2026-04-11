use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::{GBA_IO_REGISTER_HALTCNT_OFFSET, GbaIoRegisterBank};

use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiAccessSource;

const CUSTOM_HALT_ADDITIONAL_BIOS_INSTRUCTION_FETCH_COUNT: u32 = 3;
const HALT_ADDITIONAL_BIOS_INSTRUCTION_FETCH_COUNT: u32 = 3;
const STOP_ADDITIONAL_BIOS_INSTRUCTION_FETCH_COUNT: u32 = 3;

pub(super) fn estimate_custom_halt_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> Result<u32, DolrusError> {
    estimate_haltcnt_store_extra_cycle_count_for_state(
        register_bank,
        execution_mode,
        instruction_address,
        CUSTOM_HALT_ADDITIONAL_BIOS_INSTRUCTION_FETCH_COUNT,
        "CustomHalt",
    )
}

pub(super) fn estimate_halt_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> Result<u32, DolrusError> {
    estimate_haltcnt_store_extra_cycle_count_for_state(
        register_bank,
        execution_mode,
        instruction_address,
        HALT_ADDITIONAL_BIOS_INSTRUCTION_FETCH_COUNT,
        "Halt",
    )
}

pub(super) fn estimate_stop_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> Result<u32, DolrusError> {
    estimate_haltcnt_store_extra_cycle_count_for_state(
        register_bank,
        execution_mode,
        instruction_address,
        STOP_ADDITIONAL_BIOS_INSTRUCTION_FETCH_COUNT,
        "Stop",
    )
}

fn estimate_haltcnt_store_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    additional_bios_instruction_fetch_count: u32,
    software_interrupt_label: &str,
) -> Result<u32, DolrusError> {
    let halt_control_address = u32::from(GBA_IO_REGISTER_HALTCNT_OFFSET);
    let mut cycle_count = super::estimate_fixed_hle_software_interrupt_return_cycle_count_for_state(register_bank, execution_mode, instruction_address)?;
    cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        super::checked_bios_instruction_fetch_cycle_count(register_bank, additional_bios_instruction_fetch_count, software_interrupt_label)?,
        &format!("{software_interrupt_label} BIOS instruction fetches"),
    )?;
    super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        super::nonsequential_access_cycle_count(
            register_bank,
            halt_control_address,
            Arm7tdmiMemoryAccessWidth::Byte,
            GbaMachineArm7tdmiAccessSource::DataStore,
        ),
        &format!("{software_interrupt_label} HALTCNT store"),
    )
}
