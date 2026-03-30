#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionAppliedInputUpdate {
    session_step_index: usize,
    console_index: usize,
    pressed_keys_mask: u16,
    keypad_irq_requested: bool,
}

impl HeadlessGbaLinkedSessionAppliedInputUpdate {
    pub const fn new(
        session_step_index: usize,
        console_index: usize,
        pressed_keys_mask: u16,
        keypad_irq_requested: bool,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
            pressed_keys_mask,
            keypad_irq_requested,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn pressed_keys_mask(&self) -> u16 {
        self.pressed_keys_mask
    }

    pub const fn keypad_irq_requested(&self) -> bool {
        self.keypad_irq_requested
    }
}
