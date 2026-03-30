use common_errors::DolrusError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep {
    console_index: usize,
    session_step_index: usize,
    joybus_control: u16,
    joybus_status: u16,
    joybus_transmit_data: u32,
}

impl HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep {
    pub const fn new(
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> Self {
        Self {
            console_index,
            session_step_index,
            joybus_control,
            joybus_status,
            joybus_transmit_data,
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

    pub const fn joybus_transmit_data(&self) -> u32 {
        self.joybus_transmit_data
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionJoybusHostTransferStep {
    GameBoyPlayer(HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep),
}

impl From<HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep> for HeadlessGbaLinkedSessionJoybusHostTransferStep {
    fn from(joybus_host_transfer_step: HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep) -> Self {
        Self::GameBoyPlayer(joybus_host_transfer_step)
    }
}

impl HeadlessGbaLinkedSessionJoybusHostTransferStep {
    pub const fn console_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(joybus_host_transfer_step) => joybus_host_transfer_step.console_index(),
        }
    }

    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(joybus_host_transfer_step) => joybus_host_transfer_step.session_step_index(),
        }
    }

    pub const fn joybus_control(&self) -> u16 {
        match self {
            Self::GameBoyPlayer(joybus_host_transfer_step) => joybus_host_transfer_step.joybus_control(),
        }
    }

    pub const fn joybus_status(&self) -> u16 {
        match self {
            Self::GameBoyPlayer(joybus_host_transfer_step) => joybus_host_transfer_step.joybus_status(),
        }
    }

    pub const fn joybus_transmit_data(&self) -> u32 {
        match self {
            Self::GameBoyPlayer(joybus_host_transfer_step) => joybus_host_transfer_step.joybus_transmit_data(),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionJoybusHostTransferScript {
    joybus_host_transfer_steps: Vec<HeadlessGbaLinkedSessionJoybusHostTransferStep>,
}

impl HeadlessGbaLinkedSessionJoybusHostTransferScript {
    pub fn with_host_transfer_step(
        mut self,
        joybus_host_transfer_step: HeadlessGbaLinkedSessionJoybusHostTransferStep,
    ) -> Result<Self, DolrusError> {
        if self
            .joybus_host_transfer_steps
            .iter()
            .any(|existing_joybus_host_transfer_step| {
                existing_joybus_host_transfer_step.console_index() == joybus_host_transfer_step.console_index()
                    && existing_joybus_host_transfer_step.session_step_index() == joybus_host_transfer_step.session_step_index()
            })
        {
            return Err(DolrusError::new(format!(
                "app-headless already has a JoyBus host-transfer update for GBA console {} at session step {}",
                joybus_host_transfer_step.console_index(),
                joybus_host_transfer_step.session_step_index()
            )));
        }

        self.joybus_host_transfer_steps.push(joybus_host_transfer_step);
        self.joybus_host_transfer_steps
            .sort_by_key(|joybus_host_transfer_step| (joybus_host_transfer_step.session_step_index(), joybus_host_transfer_step.console_index()));

        Ok(self)
    }

    pub fn has_joybus_host_transfer_steps(&self) -> bool {
        !self.joybus_host_transfer_steps.is_empty()
    }

    pub fn highest_configured_console_index(&self) -> Option<usize> {
        self.joybus_host_transfer_steps
            .iter()
            .map(HeadlessGbaLinkedSessionJoybusHostTransferStep::console_index)
            .max()
    }

    pub fn joybus_host_transfer_steps(&self) -> &[HeadlessGbaLinkedSessionJoybusHostTransferStep] {
        &self.joybus_host_transfer_steps
    }
}

#[cfg(test)]
mod tests {
    use super::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep, HeadlessGbaLinkedSessionJoybusHostTransferScript,
        HeadlessGbaLinkedSessionJoybusHostTransferStep,
    };

    #[test]
    fn with_host_transfer_step_orders_updates_by_session_step_then_console() {
        let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
            .with_host_transfer_step(game_boy_player_host_transfer_step(1, 2, 0x0040, 0x0030, 0x5566_7788))
            .unwrap()
            .with_host_transfer_step(game_boy_player_host_transfer_step(0, 1, 0x0000, 0x0000, 0x1122_3344))
            .unwrap()
            .with_host_transfer_step(game_boy_player_host_transfer_step(0, 2, 0x0001, 0x0002, 0x99AA_BBCC))
            .unwrap();

        assert_eq!(
            joybus_host_transfer_script.joybus_host_transfer_steps(),
            &[
                game_boy_player_host_transfer_step(0, 1, 0x0000, 0x0000, 0x1122_3344),
                game_boy_player_host_transfer_step(0, 2, 0x0001, 0x0002, 0x99AA_BBCC),
                game_boy_player_host_transfer_step(1, 2, 0x0040, 0x0030, 0x5566_7788),
            ]
        );
        assert_eq!(joybus_host_transfer_script.highest_configured_console_index(), Some(1));
    }

    #[test]
    fn with_host_transfer_step_rejects_duplicate_console_and_step_pairs() {
        let error = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
            .with_host_transfer_step(game_boy_player_host_transfer_step(0, 1, 0x0000, 0x0000, 0x1122_3344))
            .unwrap()
            .with_host_transfer_step(game_boy_player_host_transfer_step(0, 1, 0x0040, 0x0030, 0x5566_7788))
            .unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless already has a JoyBus host-transfer update for GBA console 0 at session step 1"
        );
    }

    fn game_boy_player_host_transfer_step(
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> HeadlessGbaLinkedSessionJoybusHostTransferStep {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep::new(console_index, session_step_index, joybus_control, joybus_status, joybus_transmit_data)
            .into()
    }
}
