use common_errors::DolrusError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep {
    console_index: usize,
    session_step_index: usize,
    joybus_control: u16,
    joybus_status: u16,
}

impl HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep {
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionJoybusModeStep {
    GameBoyPlayer(HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep),
}

impl From<HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep> for HeadlessGbaLinkedSessionJoybusModeStep {
    fn from(joybus_mode_step: HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep) -> Self {
        Self::GameBoyPlayer(joybus_mode_step)
    }
}

impl HeadlessGbaLinkedSessionJoybusModeStep {
    pub const fn console_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(joybus_mode_step) => joybus_mode_step.console_index(),
        }
    }

    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(joybus_mode_step) => joybus_mode_step.session_step_index(),
        }
    }

    pub const fn joybus_control(&self) -> u16 {
        match self {
            Self::GameBoyPlayer(joybus_mode_step) => joybus_mode_step.joybus_control(),
        }
    }

    pub const fn joybus_status(&self) -> u16 {
        match self {
            Self::GameBoyPlayer(joybus_mode_step) => joybus_mode_step.joybus_status(),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionJoybusModeScript {
    joybus_mode_steps: Vec<HeadlessGbaLinkedSessionJoybusModeStep>,
}

impl HeadlessGbaLinkedSessionJoybusModeScript {
    pub fn with_mode_step(
        mut self,
        joybus_mode_step: HeadlessGbaLinkedSessionJoybusModeStep,
    ) -> Result<Self, DolrusError> {
        if self.joybus_mode_steps.iter().any(|existing_joybus_mode_step| {
            existing_joybus_mode_step.console_index() == joybus_mode_step.console_index()
                && existing_joybus_mode_step.session_step_index() == joybus_mode_step.session_step_index()
        }) {
            return Err(DolrusError::new(format!(
                "app-headless already has a JoyBus mode update for GBA console {} at session step {}",
                joybus_mode_step.console_index(),
                joybus_mode_step.session_step_index()
            )));
        }

        self.joybus_mode_steps.push(joybus_mode_step);
        self.joybus_mode_steps
            .sort_by_key(|joybus_mode_step| (joybus_mode_step.session_step_index(), joybus_mode_step.console_index()));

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
    use super::{HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep, HeadlessGbaLinkedSessionJoybusModeScript, HeadlessGbaLinkedSessionJoybusModeStep};

    #[test]
    fn with_mode_step_orders_updates_by_session_step_then_console() {
        let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
            .with_mode_step(game_boy_player_mode_step(1, 2, 0x0040, 0x0030))
            .unwrap()
            .with_mode_step(game_boy_player_mode_step(0, 1, 0x0000, 0x0000))
            .unwrap()
            .with_mode_step(game_boy_player_mode_step(0, 2, 0x0001, 0x0002))
            .unwrap();

        assert_eq!(
            joybus_mode_script.joybus_mode_steps(),
            &[
                game_boy_player_mode_step(0, 1, 0x0000, 0x0000),
                game_boy_player_mode_step(0, 2, 0x0001, 0x0002),
                game_boy_player_mode_step(1, 2, 0x0040, 0x0030),
            ]
        );
        assert_eq!(joybus_mode_script.highest_configured_console_index(), Some(1));
    }

    #[test]
    fn with_mode_step_rejects_duplicate_console_and_step_pairs() {
        let error = HeadlessGbaLinkedSessionJoybusModeScript::default()
            .with_mode_step(game_boy_player_mode_step(0, 1, 0x0000, 0x0000))
            .unwrap()
            .with_mode_step(game_boy_player_mode_step(0, 1, 0x0040, 0x0030))
            .unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless already has a JoyBus mode update for GBA console 0 at session step 1"
        );
    }

    fn game_boy_player_mode_step(
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> HeadlessGbaLinkedSessionJoybusModeStep {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep::new(console_index, session_step_index, joybus_control, joybus_status).into()
    }
}
