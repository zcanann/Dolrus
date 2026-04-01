use common_errors::DolrusError;
use emulation_gba_interrupts::{GbaInterruptKind, request_interrupt};

use super::{GbaMachine, arm7tdmi_irq_delivery::synchronize_arm7tdmi_irq_entry_delay};

impl GbaMachine {
    pub fn request_game_pak_interrupt(&mut self) -> Result<(), DolrusError> {
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            request_interrupt(register_bank, GbaInterruptKind::GamePak);
            Ok(())
        })?;
        synchronize_arm7tdmi_irq_entry_delay(self)
    }
}
