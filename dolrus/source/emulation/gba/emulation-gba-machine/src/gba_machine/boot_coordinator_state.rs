use common_errors::DolrusError;
use emulation_gba_interrupts::has_enabled_pending_interrupts;
use emulation_gba_io::GBA_IO_REGISTER_POSTFLG_OFFSET;

use super::GbaMachine;
use crate::GbaMachineBootCoordinatorState;

impl GbaMachine {
    /// Captures the machine-owned boot/runtime coordination state that sits outside loaded media.
    pub fn boot_coordinator_state(&self) -> Result<GbaMachineBootCoordinatorState, DolrusError> {
        let post_boot_flag = self
            .memory_map
            .with_io_register_bank(|register_bank| Ok(register_bank.post_boot_flag()))?;

        Ok(GbaMachineBootCoordinatorState::new(
            post_boot_flag,
            self.arm7tdmi_low_power_state,
            self.arm7tdmi_irq_entry_delay_remaining_cycles,
        ))
    }

    /// Restores the narrow machine-owned boot/runtime coordination state.
    pub fn restore_boot_coordinator_state(
        &mut self,
        state: GbaMachineBootCoordinatorState,
    ) -> Result<(), DolrusError> {
        if state.post_boot_flag() > 1 {
            return Err(DolrusError::new(format!(
                "gba boot coordinator state post boot flag {} is outside the supported range 0..=1",
                state.post_boot_flag()
            )));
        }
        if state.low_power_mode().is_some() && state.post_boot_flag() == 0 {
            return Err(DolrusError::new(
                "gba boot coordinator state cannot restore a low power mode while the post boot flag is clear",
            ));
        }

        let has_matching_pending_interrupt = self
            .memory_map
            .with_io_register_bank(|register_bank| Ok(has_enabled_pending_interrupts(register_bank)))?;
        if state.pending_irq_entry_delay_cycles().is_some() && !has_matching_pending_interrupt {
            return Err(DolrusError::new(
                "gba boot coordinator state cannot restore a pending IRQ delivery delay without an enabled pending interrupt",
            ));
        }

        self.memory_map.with_io_register_bank_mut(|register_bank| {
            let current_system_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?;
            let next_system_control = (current_system_control & 0xFF00) | u16::from(state.post_boot_flag());
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), next_system_control)
        })?;
        self.arm7tdmi_low_power_state = state.low_power_mode();
        self.arm7tdmi_irq_entry_delay_remaining_cycles = state.pending_irq_entry_delay_cycles();

        Ok(())
    }
}
