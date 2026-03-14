use crate::{GBA_KEY_MASK, GbaKeyInterruptCondition};

const GBA_KEY_CONTROL_IRQ_ENABLE_MASK: u16 = 0x4000;
const GBA_KEY_CONTROL_AND_CONDITION_MASK: u16 = 0x8000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaKeyControl {
    register_value: u16,
}

impl GbaKeyControl {
    pub const fn new(register_value: u16) -> Self {
        Self { register_value }
    }

    pub const fn register_value(self) -> u16 {
        self.register_value
    }

    pub const fn selected_keys_mask(self) -> u16 {
        self.register_value & GBA_KEY_MASK
    }

    pub const fn keypad_irq_enabled(self) -> bool {
        self.register_value & GBA_KEY_CONTROL_IRQ_ENABLE_MASK != 0
    }

    pub const fn interrupt_condition(self) -> GbaKeyInterruptCondition {
        if self.register_value & GBA_KEY_CONTROL_AND_CONDITION_MASK != 0 {
            GbaKeyInterruptCondition::AllSelected
        } else {
            GbaKeyInterruptCondition::AnySelected
        }
    }

    pub const fn interrupt_condition_matches(
        self,
        pressed_keys_mask: u16,
    ) -> bool {
        let selected_keys_mask = self.selected_keys_mask();
        let pressed_keys_mask = pressed_keys_mask & GBA_KEY_MASK;

        match self.interrupt_condition() {
            GbaKeyInterruptCondition::AnySelected => pressed_keys_mask & selected_keys_mask != 0,
            GbaKeyInterruptCondition::AllSelected => selected_keys_mask == (pressed_keys_mask & selected_keys_mask),
        }
    }
}
