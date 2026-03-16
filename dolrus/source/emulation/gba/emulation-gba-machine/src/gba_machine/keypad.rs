use common_errors::DolrusError;
use emulation_gba_input::GbaKey;

use super::{GbaMachine, arm7tdmi_irq_delivery::synchronize_arm7tdmi_irq_entry_delay};

impl GbaMachine {
    pub fn press_key(
        &mut self,
        gba_key: GbaKey,
    ) -> Result<bool, DolrusError> {
        let keypad_interrupt_requested = {
            let input_controller = &mut self.input_controller;
            self.memory_map
                .with_io_register_bank_mut(|register_bank| Ok(input_controller.press_key(register_bank, gba_key)))?
        };
        synchronize_arm7tdmi_irq_entry_delay(self)?;

        Ok(keypad_interrupt_requested)
    }

    pub fn release_key(
        &mut self,
        gba_key: GbaKey,
    ) -> Result<bool, DolrusError> {
        let keypad_interrupt_requested = {
            let input_controller = &mut self.input_controller;
            self.memory_map
                .with_io_register_bank_mut(|register_bank| Ok(input_controller.release_key(register_bank, gba_key)))?
        };
        synchronize_arm7tdmi_irq_entry_delay(self)?;

        Ok(keypad_interrupt_requested)
    }

    pub fn set_pressed_keys(
        &mut self,
        pressed_keys_mask: u16,
    ) -> Result<bool, DolrusError> {
        let keypad_interrupt_requested = {
            let input_controller = &mut self.input_controller;
            self.memory_map
                .with_io_register_bank_mut(|register_bank| Ok(input_controller.set_pressed_keys(register_bank, pressed_keys_mask)))?
        };
        synchronize_arm7tdmi_irq_entry_delay(self)?;

        Ok(keypad_interrupt_requested)
    }

    pub fn write_key_control(
        &mut self,
        key_control_value: u16,
    ) -> Result<u16, DolrusError> {
        let observed_key_control = {
            let input_controller = &mut self.input_controller;
            self.memory_map
                .with_io_register_bank_mut(|register_bank| input_controller.write_key_control(register_bank, key_control_value))?
        };
        synchronize_arm7tdmi_irq_entry_delay(self)?;

        Ok(observed_key_control)
    }
}
