use common_errors::DolrusError;
use emulation_gba_input::GBA_KEY_MASK;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionPressedKeysStep {
    console_index: usize,
    session_step_index: usize,
    pressed_keys_mask: u16,
}

impl HeadlessGbaLinkedSessionPressedKeysStep {
    pub const fn new(
        console_index: usize,
        session_step_index: usize,
        pressed_keys_mask: u16,
    ) -> Self {
        Self {
            console_index,
            session_step_index,
            pressed_keys_mask,
        }
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn pressed_keys_mask(&self) -> u16 {
        self.pressed_keys_mask
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionInputScript {
    pressed_keys_steps: Vec<HeadlessGbaLinkedSessionPressedKeysStep>,
}

impl HeadlessGbaLinkedSessionInputScript {
    pub fn with_pressed_keys_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
        pressed_keys_mask: u16,
    ) -> Result<Self, DolrusError> {
        if pressed_keys_mask & !GBA_KEY_MASK != 0 {
            return Err(DolrusError::new(format!(
                "app-headless expected the pressed-key update for GBA console {console_index} at session step {session_step_index} to stay within the 10 GBA keypad bits (0x{GBA_KEY_MASK:04X})"
            )));
        }

        if self
            .pressed_keys_steps
            .iter()
            .any(|pressed_keys_step| pressed_keys_step.console_index == console_index && pressed_keys_step.session_step_index == session_step_index)
        {
            return Err(DolrusError::new(format!(
                "app-headless already has a pressed-key update for GBA console {console_index} at session step {session_step_index}"
            )));
        }

        self.pressed_keys_steps
            .push(HeadlessGbaLinkedSessionPressedKeysStep::new(
                console_index,
                session_step_index,
                pressed_keys_mask,
            ));
        self.pressed_keys_steps
            .sort_by_key(|pressed_keys_step| (pressed_keys_step.session_step_index, pressed_keys_step.console_index));

        Ok(self)
    }

    pub fn has_pressed_keys_steps(&self) -> bool {
        !self.pressed_keys_steps.is_empty()
    }

    pub fn highest_configured_console_index(&self) -> Option<usize> {
        self.pressed_keys_steps
            .iter()
            .map(HeadlessGbaLinkedSessionPressedKeysStep::console_index)
            .max()
    }

    pub fn pressed_keys_steps(&self) -> &[HeadlessGbaLinkedSessionPressedKeysStep] {
        &self.pressed_keys_steps
    }
}

#[cfg(test)]
mod tests {
    use super::{HeadlessGbaLinkedSessionInputScript, HeadlessGbaLinkedSessionPressedKeysStep};

    #[test]
    fn with_pressed_keys_step_orders_updates_by_session_step_then_console() {
        let input_script = HeadlessGbaLinkedSessionInputScript::default()
            .with_pressed_keys_step(1, 2, 0x0002)
            .unwrap()
            .with_pressed_keys_step(0, 1, 0x0001)
            .unwrap()
            .with_pressed_keys_step(0, 2, 0x0004)
            .unwrap();

        assert_eq!(
            input_script.pressed_keys_steps(),
            &[
                HeadlessGbaLinkedSessionPressedKeysStep::new(0, 1, 0x0001),
                HeadlessGbaLinkedSessionPressedKeysStep::new(0, 2, 0x0004),
                HeadlessGbaLinkedSessionPressedKeysStep::new(1, 2, 0x0002),
            ]
        );
        assert_eq!(input_script.highest_configured_console_index(), Some(1));
    }

    #[test]
    fn with_pressed_keys_step_rejects_duplicate_console_and_step_pairs() {
        let error = HeadlessGbaLinkedSessionInputScript::default()
            .with_pressed_keys_step(0, 1, 0x0001)
            .unwrap()
            .with_pressed_keys_step(0, 1, 0x0000)
            .unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless already has a pressed-key update for GBA console 0 at session step 1"
        );
    }

    #[test]
    fn with_pressed_keys_step_rejects_masks_outside_the_gba_keypad_range() {
        let error = HeadlessGbaLinkedSessionInputScript::default()
            .with_pressed_keys_step(0, 1, 0x0400)
            .unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless expected the pressed-key update for GBA console 0 at session step 1 to stay within the 10 GBA keypad bits (0x03FF)"
        );
    }
}
