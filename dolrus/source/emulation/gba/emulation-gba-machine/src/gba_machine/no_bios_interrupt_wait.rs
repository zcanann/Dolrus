use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

use super::{GbaMachine, arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState};

pub(super) const GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS: u32 = 0x03FF_FFF8;

impl GbaMachine {
    pub(super) fn apply_intr_wait(
        &mut self,
        discard_existing: bool,
        interrupt_mask: u16,
    ) -> Result<(), DolrusError> {
        if discard_existing {
            self.clear_no_bios_irq_acknowledge_flags(interrupt_mask)?;
        }

        if self.no_bios_irq_acknowledge_flags()? & interrupt_mask == 0 {
            self.arm7tdmi_low_power_state = Some(GbaMachineArm7tdmiLowPowerState::Halt);
            return Ok(());
        }

        self.clear_no_bios_irq_acknowledge_flags(interrupt_mask)
    }

    pub(super) fn no_bios_irq_acknowledge_flags(&mut self) -> Result<u16, DolrusError> {
        Ok(self
            .memory_map
            .load(GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword)? as u16)
    }

    pub(super) fn record_no_bios_irq_acknowledge_flags(
        &mut self,
        interrupt_mask: u16,
    ) -> Result<(), DolrusError> {
        let next_acknowledge_flags = self.no_bios_irq_acknowledge_flags()? | interrupt_mask;
        self.memory_map.store(
            GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Halfword,
            u32::from(next_acknowledge_flags),
        )
    }

    fn clear_no_bios_irq_acknowledge_flags(
        &mut self,
        interrupt_mask: u16,
    ) -> Result<(), DolrusError> {
        let next_acknowledge_flags = self.no_bios_irq_acknowledge_flags()? & !interrupt_mask;
        self.memory_map.store(
            GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Halfword,
            u32::from(next_acknowledge_flags),
        )
    }
}
