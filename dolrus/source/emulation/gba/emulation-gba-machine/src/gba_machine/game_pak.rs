use common_errors::DolrusError;
use emulation_gba_interrupts::{GbaInterruptKind, request_interrupt};

use super::{
    GbaMachine,
    arm7tdmi_irq_delivery::{extend_arm7tdmi_irq_entry_delay_cycles, synchronize_arm7tdmi_irq_entry_delay},
};

impl GbaMachine {
    pub fn request_game_pak_interrupt(&mut self) -> Result<(), DolrusError> {
        self.request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(0)
    }

    pub fn request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(
        &mut self,
        additional_irq_entry_delay_cycles: u32,
    ) -> Result<(), DolrusError> {
        let irq_delay_was_inactive = self.arm7tdmi_irq_entry_delay_remaining_cycles.is_none();
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            request_interrupt(register_bank, GbaInterruptKind::GamePak);
            Ok(())
        })?;
        synchronize_arm7tdmi_irq_entry_delay(self)?;
        if irq_delay_was_inactive && self.arm7tdmi_irq_entry_delay_remaining_cycles.is_some() {
            extend_arm7tdmi_irq_entry_delay_cycles(self, additional_irq_entry_delay_cycles);
        } else if irq_delay_was_inactive && additional_irq_entry_delay_cycles != 0 && self.pending_game_pak_irq_entry_delay_cycles.is_none() {
            self.pending_game_pak_irq_entry_delay_cycles = Some(additional_irq_entry_delay_cycles);
        }

        Ok(())
    }
}
