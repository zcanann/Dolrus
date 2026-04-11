use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::{GBA_IO_REGISTER_IME_OFFSET, GbaIoRegisterBank};

use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiAccessSource;
use crate::gba_machine::no_bios_interrupt_wait::GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS;

pub(super) fn estimate_intr_wait_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    discard_existing: bool,
    enters_halt_state: bool,
) -> Result<u32, DolrusError> {
    let ime_register_address = u32::from(GBA_IO_REGISTER_IME_OFFSET);
    let mut cycle_count = super::estimate_fixed_hle_software_interrupt_return_cycle_count_for_state(register_bank, execution_mode, instruction_address)?;
    cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        super::nonsequential_access_cycle_count(
            register_bank,
            ime_register_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
            GbaMachineArm7tdmiAccessSource::DataStore,
        ),
        "IntrWait IME disable store",
    )?;
    cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        super::nonsequential_access_cycle_count(
            register_bank,
            GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Halfword,
            GbaMachineArm7tdmiAccessSource::DataLoad,
        ),
        "IntrWait acknowledge-flag load",
    )?;

    if discard_existing {
        cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            super::nonsequential_access_cycle_count(
                register_bank,
                GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS,
                Arm7tdmiMemoryAccessWidth::Halfword,
                GbaMachineArm7tdmiAccessSource::DataStore,
            ),
            "IntrWait discard-existing acknowledge store",
        )?;
    }

    if !enters_halt_state {
        cycle_count = super::checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            super::nonsequential_access_cycle_count(
                register_bank,
                GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS,
                Arm7tdmiMemoryAccessWidth::Halfword,
                GbaMachineArm7tdmiAccessSource::DataStore,
            ),
            "IntrWait acknowledged-flag rewrite",
        )?;
    }

    super::checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        super::nonsequential_access_cycle_count(
            register_bank,
            ime_register_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
            GbaMachineArm7tdmiAccessSource::DataStore,
        ),
        "IntrWait IME enable store",
    )
}
