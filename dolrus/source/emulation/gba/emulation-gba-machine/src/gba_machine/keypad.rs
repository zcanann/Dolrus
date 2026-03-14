use common_errors::DolrusError;
use emulation_gba_input::GbaKey;
use emulation_gba_io::GBA_IO_REGISTER_KEYCNT_OFFSET;

use super::GbaMachine;

impl GbaMachine {
    pub fn is_key_pressed(
        &self,
        gba_key: GbaKey,
    ) -> bool {
        self.input_controller.is_key_pressed(gba_key)
    }

    pub fn key_input_register_value(&self) -> u16 {
        self.input_controller.key_input_register_value()
    }

    pub fn press_key(
        &mut self,
        gba_key: GbaKey,
    ) -> Result<bool, DolrusError> {
        let input_controller = &mut self.input_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| Ok(input_controller.press_key(register_bank, gba_key)))
    }

    pub fn pressed_keys_mask(&self) -> u16 {
        self.input_controller.pressed_keys_mask()
    }

    pub fn release_key(
        &mut self,
        gba_key: GbaKey,
    ) -> Result<bool, DolrusError> {
        let input_controller = &mut self.input_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| Ok(input_controller.release_key(register_bank, gba_key)))
    }

    pub fn set_pressed_keys(
        &mut self,
        pressed_keys_mask: u16,
    ) -> Result<bool, DolrusError> {
        let input_controller = &mut self.input_controller;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| Ok(input_controller.set_pressed_keys(register_bank, pressed_keys_mask)))
    }

    pub fn write_key_control(
        &mut self,
        key_control_value: u16,
    ) -> Result<u16, DolrusError> {
        let input_controller = &mut self.input_controller;
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_KEYCNT_OFFSET), key_control_value)?;
            input_controller.refresh_keypad_interrupt(register_bank);
            Ok(register_bank.key_control())
        })
    }
}
