use common_errors::DolrusError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionJoybusModeStep {
    console_index: usize,
    session_step_index: usize,
    joybus_control: u16,
    joybus_status: u16,
}

impl HeadlessGbaLinkedSessionJoybusModeStep {
    pub const fn new(
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> Self {
        Self {
            console_index,
            session_step_index,
            joybus_control,
            joybus_status,
        }
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn joybus_control(&self) -> u16 {
        self.joybus_control
    }

    pub const fn joybus_status(&self) -> u16 {
        self.joybus_status
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionJoybusModeScript {
    joybus_mode_steps: Vec<HeadlessGbaLinkedSessionJoybusModeStep>,
}

impl HeadlessGbaLinkedSessionJoybusModeScript {
    pub fn with_joybus_mode_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> Result<Self, DolrusError> {
        if self
            .joybus_mode_steps
            .iter()
            .any(|joybus_mode_step| joybus_mode_step.console_index == console_index && joybus_mode_step.session_step_index == session_step_index)
        {
            return Err(DolrusError::new(format!(
                "app-headless already has a JoyBus mode update for GBA console {console_index} at session step {session_step_index}"
            )));
        }

        self.joybus_mode_steps
            .push(HeadlessGbaLinkedSessionJoybusModeStep::new(
                console_index,
                session_step_index,
                joybus_control,
                joybus_status,
            ));
        self.joybus_mode_steps
            .sort_by_key(|joybus_mode_step| (joybus_mode_step.session_step_index, joybus_mode_step.console_index));

        Ok(self)
    }

    pub fn has_joybus_mode_steps(&self) -> bool {
        !self.joybus_mode_steps.is_empty()
    }

    pub fn highest_configured_console_index(&self) -> Option<usize> {
        self.joybus_mode_steps
            .iter()
            .map(HeadlessGbaLinkedSessionJoybusModeStep::console_index)
            .max()
    }

    pub fn joybus_mode_steps(&self) -> &[HeadlessGbaLinkedSessionJoybusModeStep] {
        &self.joybus_mode_steps
    }
}

#[cfg(test)]
mod tests {
    use super::{HeadlessGbaLinkedSessionJoybusModeScript, HeadlessGbaLinkedSessionJoybusModeStep};

    #[test]
    fn with_joybus_mode_step_orders_updates_by_session_step_then_console() {
        let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
            .with_joybus_mode_step(1, 2, 0x0040, 0x0030)
            .unwrap()
            .with_joybus_mode_step(0, 1, 0x0000, 0x0000)
            .unwrap()
            .with_joybus_mode_step(0, 2, 0x0001, 0x0002)
            .unwrap();

        assert_eq!(
            joybus_mode_script.joybus_mode_steps(),
            &[
                HeadlessGbaLinkedSessionJoybusModeStep::new(0, 1, 0x0000, 0x0000),
                HeadlessGbaLinkedSessionJoybusModeStep::new(0, 2, 0x0001, 0x0002),
                HeadlessGbaLinkedSessionJoybusModeStep::new(1, 2, 0x0040, 0x0030),
            ]
        );
        assert_eq!(joybus_mode_script.highest_configured_console_index(), Some(1));
    }

    #[test]
    fn with_joybus_mode_step_rejects_duplicate_console_and_step_pairs() {
        let error = HeadlessGbaLinkedSessionJoybusModeScript::default()
            .with_joybus_mode_step(0, 1, 0x0000, 0x0000)
            .unwrap()
            .with_joybus_mode_step(0, 1, 0x0040, 0x0030)
            .unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless already has a JoyBus mode update for GBA console 0 at session step 1"
        );
    }
}
