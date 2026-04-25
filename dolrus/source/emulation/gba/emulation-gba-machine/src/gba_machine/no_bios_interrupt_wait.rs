use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_io::GBA_IO_REGISTER_IME_OFFSET;

use super::{
    GbaMachine, arm7tdmi_execution_diagnostics::GbaMachineArm7tdmiMachineWorkRamWriteContext, arm7tdmi_irq_delivery::synchronize_arm7tdmi_irq_entry_delay,
    arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState,
};

pub(in crate::gba_machine) const GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS: u32 = 0x03FF_FFF8;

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
        self.memory_map
            .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0))?;
        let interrupt_was_acknowledged = self.consume_no_bios_intr_wait_acknowledge_flags(discard_existing, interrupt_mask)?;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))?;
        synchronize_arm7tdmi_irq_entry_delay(self)?;

        if !interrupt_was_acknowledged {
            self.pending_no_bios_intr_wait_interrupt_mask = Some(interrupt_mask);
            self.arm7tdmi_low_power_state = Some(GbaMachineArm7tdmiLowPowerState::Halt);
            return Ok(());
        }

        self.pending_no_bios_intr_wait_interrupt_mask = None;
        Ok(())
    }

    pub(super) fn complete_pending_no_bios_intr_wait_after_irq_handler_return(&mut self) -> Result<bool, DolrusError> {
        let Some(interrupt_mask) = self.pending_no_bios_intr_wait_interrupt_mask else {
            return Ok(true);
        };

        if !self.consume_no_bios_intr_wait_acknowledge_flags(false, interrupt_mask)? {
            self.arm7tdmi_low_power_state = Some(GbaMachineArm7tdmiLowPowerState::Halt);
            return Ok(false);
        }

        self.pending_no_bios_intr_wait_interrupt_mask = None;
        Ok(true)
    }

    pub(super) fn complete_pending_no_bios_intr_wait_from_requested_interrupt(
        &mut self,
        interrupt_mask: u16,
    ) -> Result<bool, DolrusError> {
        let Some(pending_interrupt_mask) = self.pending_no_bios_intr_wait_interrupt_mask else {
            return Ok(false);
        };
        let acknowledged_interrupt_mask = pending_interrupt_mask & interrupt_mask;
        if acknowledged_interrupt_mask == 0 {
            return Ok(false);
        }

        self.record_no_bios_irq_acknowledge_flags(acknowledged_interrupt_mask)?;
        if !self.consume_no_bios_intr_wait_acknowledge_flags(false, pending_interrupt_mask)? {
            return Ok(false);
        }

        self.pending_no_bios_intr_wait_interrupt_mask = None;
        self.arm7tdmi_low_power_state = None;
        Ok(true)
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
        self.write_no_bios_irq_acknowledge_flags(next_acknowledge_flags)
    }

    fn consume_no_bios_intr_wait_acknowledge_flags(
        &mut self,
        discard_existing: bool,
        interrupt_mask: u16,
    ) -> Result<bool, DolrusError> {
        let mut acknowledge_flags = self.no_bios_irq_acknowledge_flags()?;
        if discard_existing {
            acknowledge_flags &= !interrupt_mask;
            self.write_no_bios_irq_acknowledge_flags(acknowledge_flags)?;
        }

        let acknowledged_interrupt_mask = acknowledge_flags & interrupt_mask;
        if acknowledged_interrupt_mask == 0 {
            return Ok(false);
        }

        let remaining_acknowledge_flags = acknowledge_flags & !acknowledged_interrupt_mask;
        self.write_no_bios_irq_acknowledge_flags(remaining_acknowledge_flags)?;
        Ok(true)
    }

    fn write_no_bios_irq_acknowledge_flags(
        &mut self,
        acknowledge_flags: u16,
    ) -> Result<(), DolrusError> {
        self.store_machine_work_ram_value(
            GbaMachineArm7tdmiMachineWorkRamWriteContext::NoBiosIrqAcknowledgeFlagsUpdate,
            GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Halfword,
            u32::from(acknowledge_flags),
        )
    }
}
