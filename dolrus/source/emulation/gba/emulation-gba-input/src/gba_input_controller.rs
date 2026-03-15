mod register_write_dispatch;

use emulation_gba_interrupts::{GbaInterruptKind, request_interrupt};
use emulation_gba_io::GbaIoRegisterBank;

use crate::{GBA_KEY_COUNT, GBA_KEY_MASK, GbaKey, GbaKeyControl, GbaKeyInterruptCondition};

const GBA_KEYPAD_INTERRUPT_LATCH_EMPTY: u16 = 1u16 << GBA_KEY_COUNT;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaInputController {
    pressed_keys_mask: u16,
    keypad_interrupt_latch: u16,
    observed_key_control_register_value: u16,
}

impl Default for GbaInputController {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaInputController {
    pub fn new() -> Self {
        Self {
            pressed_keys_mask: 0,
            keypad_interrupt_latch: GBA_KEYPAD_INTERRUPT_LATCH_EMPTY,
            observed_key_control_register_value: 0,
        }
    }

    pub fn key_input_register_value(&self) -> u16 {
        GBA_KEY_MASK ^ self.pressed_keys_mask
    }

    pub fn pressed_keys_mask(&self) -> u16 {
        self.pressed_keys_mask
    }

    pub fn is_key_pressed(
        &self,
        gba_key: GbaKey,
    ) -> bool {
        self.pressed_keys_mask & gba_key.bit_mask() != 0
    }

    pub fn press_key(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        gba_key: GbaKey,
    ) -> bool {
        self.set_pressed_keys(register_bank, self.pressed_keys_mask | gba_key.bit_mask())
    }

    pub fn release_key(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        gba_key: GbaKey,
    ) -> bool {
        self.set_pressed_keys(register_bank, self.pressed_keys_mask & !gba_key.bit_mask())
    }

    pub fn set_pressed_keys(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        pressed_keys_mask: u16,
    ) -> bool {
        self.pressed_keys_mask = pressed_keys_mask & GBA_KEY_MASK;
        register_bank.set_key_input_register_value(self.key_input_register_value());

        self.refresh_keypad_interrupt(register_bank)
    }

    pub fn refresh_keypad_interrupt(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> bool {
        let key_control_register_value = register_bank.key_control();
        self.synchronize_key_control_tracking(key_control_register_value);

        let key_control = GbaKeyControl::new(key_control_register_value);
        if !key_control.keypad_irq_enabled() {
            return false;
        }

        let previous_keypad_interrupt_latch = self.keypad_interrupt_latch;
        self.keypad_interrupt_latch = self.pressed_keys_mask;

        if key_control.interrupt_condition_matches(self.pressed_keys_mask) {
            if key_control.interrupt_condition() == GbaKeyInterruptCondition::AllSelected && previous_keypad_interrupt_latch == self.pressed_keys_mask {
                return false;
            }

            request_interrupt(register_bank, GbaInterruptKind::Keypad);
            return true;
        }

        self.keypad_interrupt_latch = GBA_KEYPAD_INTERRUPT_LATCH_EMPTY;
        false
    }

    pub fn write_key_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        key_control_value: u16,
    ) -> Result<u16, common_errors::DolrusError> {
        register_bank.write_halfword(u32::from(emulation_gba_io::GBA_IO_REGISTER_KEYCNT_OFFSET), key_control_value)?;
        self.refresh_keypad_interrupt(register_bank);
        Ok(register_bank.key_control())
    }

    fn synchronize_key_control_tracking(
        &mut self,
        current_key_control_register_value: u16,
    ) {
        let previous_key_control_register_value = self.observed_key_control_register_value;
        if current_key_control_register_value == previous_key_control_register_value {
            return;
        }

        if self.keypad_interrupt_latch < GBA_KEYPAD_INTERRUPT_LATCH_EMPTY {
            // Mirror mGBA's KEYCNT reconfiguration behavior so AND-mode latching
            // survives key-selection changes without spuriously retriggering.
            let retained_latch_mask = previous_key_control_register_value | !current_key_control_register_value;
            self.keypad_interrupt_latch &= retained_latch_mask & GBA_KEY_MASK;
        }

        self.observed_key_control_register_value = current_key_control_register_value;
    }
}
