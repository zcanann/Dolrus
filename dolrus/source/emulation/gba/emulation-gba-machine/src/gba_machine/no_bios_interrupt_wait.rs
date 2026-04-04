use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_io::GBA_IO_REGISTER_IME_OFFSET;

use super::{GbaMachine, arm7tdmi_irq_delivery::synchronize_arm7tdmi_irq_entry_delay, arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState};

pub(super) const GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS: u32 = 0x03FF_FFF8;

impl GbaMachine {
    pub(super) fn apply_vblank_intr_wait(&mut self) -> Result<(), DolrusError> {
        self.arm7tdmi_register_file.write_register(1, 1)?;
        self.apply_intr_wait(true, 1)
    }

    pub(super) fn apply_intr_wait(
        &mut self,
        discard_existing: bool,
        interrupt_mask: u16,
    ) -> Result<(), DolrusError> {
        self.arm7tdmi_register_file.write_register(0, 0)?;
        if discard_existing {
            self.clear_no_bios_irq_acknowledge_flags(interrupt_mask)?;
        }

        let interrupt_was_acknowledged = self.no_bios_irq_acknowledge_flags()? & interrupt_mask != 0;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))?;
        synchronize_arm7tdmi_irq_entry_delay(self)?;

        if !interrupt_was_acknowledged {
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
