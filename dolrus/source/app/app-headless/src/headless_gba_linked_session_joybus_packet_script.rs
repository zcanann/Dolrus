use common_errors::DolrusError;
use emulation_gba_link::GbaGameBoyPlayerJoybusCommand;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep {
    command: GbaGameBoyPlayerJoybusCommand,
    console_index: usize,
    session_step_index: usize,
}

impl HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep {
    pub const fn new(
        console_index: usize,
        session_step_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Self {
        Self {
            command,
            console_index,
            session_step_index,
        }
    }

    pub const fn command(&self) -> GbaGameBoyPlayerJoybusCommand {
        self.command
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionJoybusPacketStep {
    GameBoyPlayer(HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep),
}

impl From<HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep> for HeadlessGbaLinkedSessionJoybusPacketStep {
    fn from(joybus_packet_step: HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep) -> Self {
        Self::GameBoyPlayer(joybus_packet_step)
    }
}

impl HeadlessGbaLinkedSessionJoybusPacketStep {
    pub fn decode(
        console_index: usize,
        session_step_index: usize,
        command_packet: &[u8],
    ) -> Result<Self, DolrusError> {
        Ok(HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(
            console_index,
            session_step_index,
            GbaGameBoyPlayerJoybusCommand::decode(command_packet)?,
        )
        .into())
    }

    pub const fn console_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(joybus_packet_step) => joybus_packet_step.console_index(),
        }
    }

    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(joybus_packet_step) => joybus_packet_step.session_step_index(),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionJoybusPacketScript {
    joybus_packet_steps: Vec<HeadlessGbaLinkedSessionJoybusPacketStep>,
}

impl HeadlessGbaLinkedSessionJoybusPacketScript {
    pub fn with_packet_step(
        mut self,
        joybus_packet_step: HeadlessGbaLinkedSessionJoybusPacketStep,
    ) -> Result<Self, DolrusError> {
        let console_index = joybus_packet_step.console_index();
        let session_step_index = joybus_packet_step.session_step_index();

        if self.joybus_packet_steps.iter().any(|existing_packet_step| {
            existing_packet_step.console_index() == console_index && existing_packet_step.session_step_index() == session_step_index
        }) {
            return Err(DolrusError::new(format!(
                "app-headless already has a JoyBus packet update for GBA console {console_index} at session step {session_step_index}"
            )));
        }

        self.joybus_packet_steps.push(joybus_packet_step);
        self.joybus_packet_steps
            .sort_by_key(|existing_packet_step| (existing_packet_step.session_step_index(), existing_packet_step.console_index()));

        Ok(self)
    }

    pub fn has_joybus_packet_steps(&self) -> bool {
        !self.joybus_packet_steps.is_empty()
    }

    pub fn highest_configured_console_index(&self) -> Option<usize> {
        self.joybus_packet_steps
            .iter()
            .map(HeadlessGbaLinkedSessionJoybusPacketStep::console_index)
            .max()
    }

    pub fn joybus_packet_steps(&self) -> &[HeadlessGbaLinkedSessionJoybusPacketStep] {
        &self.joybus_packet_steps
    }
}

#[cfg(test)]
mod tests {
    use emulation_gba_link::GbaGameBoyPlayerJoybusCommand;

    use super::{HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep, HeadlessGbaLinkedSessionJoybusPacketScript, HeadlessGbaLinkedSessionJoybusPacketStep};

    #[test]
    fn with_packet_step_orders_updates_by_session_step_then_console() {
        let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_packet_step(game_boy_player_packet_step(1, 2, GbaGameBoyPlayerJoybusCommand::Poll))
            .unwrap()
            .with_packet_step(game_boy_player_packet_step(0, 1, GbaGameBoyPlayerJoybusCommand::Transfer))
            .unwrap()
            .with_packet_step(game_boy_player_packet_step(
                0,
                2,
                GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 },
            ))
            .unwrap();

        assert_eq!(
            joybus_packet_script.joybus_packet_steps(),
            &[
                game_boy_player_packet_step(0, 1, GbaGameBoyPlayerJoybusCommand::Transfer),
                game_boy_player_packet_step(0, 2, GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 }),
                game_boy_player_packet_step(1, 2, GbaGameBoyPlayerJoybusCommand::Poll),
            ]
        );
        assert_eq!(joybus_packet_script.highest_configured_console_index(), Some(1));
    }

    #[test]
    fn with_packet_step_rejects_duplicate_console_and_step_pairs() {
        let error = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_packet_step(game_boy_player_packet_step(0, 1, GbaGameBoyPlayerJoybusCommand::Poll))
            .unwrap()
            .with_packet_step(game_boy_player_packet_step(0, 1, GbaGameBoyPlayerJoybusCommand::Reset))
            .unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless already has a JoyBus packet update for GBA console 0 at session step 1"
        );
    }

    fn game_boy_player_packet_step(
        console_index: usize,
        session_step_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> HeadlessGbaLinkedSessionJoybusPacketStep {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(console_index, session_step_index, command).into()
    }
}
