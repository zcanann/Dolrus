use common_errors::DolrusError;

use super::{GbaMachine, arm7tdmi_irq_delivery::request_game_pak_interrupt_from_register_bank};

impl GbaMachine {
    #[cfg(test)]
    pub(crate) fn request_game_pak_interrupt(&mut self) -> Result<(), DolrusError> {
        self.request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(0)
    }

    pub(crate) fn request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(
        &mut self,
        additional_irq_entry_delay_cycles: u32,
    ) -> Result<(), DolrusError> {
        let irq_entry_delay_remaining_cycles = &mut self.arm7tdmi_irq_entry_delay_remaining_cycles;
        let active_game_pak_irq_entry_delay_cycles = &mut self.active_game_pak_irq_entry_delay_cycles;
        let pending_game_pak_irq_entry_delay_cycles = &mut self.pending_game_pak_irq_entry_delay_cycles;
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            request_game_pak_interrupt_from_register_bank(
                register_bank,
                irq_entry_delay_remaining_cycles,
                active_game_pak_irq_entry_delay_cycles,
                pending_game_pak_irq_entry_delay_cycles,
                additional_irq_entry_delay_cycles,
            );
            Ok(())
        })?;

        Ok(())
    }
}
