use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate {
    command: GbaGameBoyPlayerJoybusCommand,
    console_index: usize,
    response: GbaGameBoyPlayerJoybusResponse,
    session_step_index: usize,
}

impl HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate {
    pub const fn new(
        session_step_index: usize,
        console_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
        response: GbaGameBoyPlayerJoybusResponse,
    ) -> Self {
        Self {
            command,
            console_index,
            response,
            session_step_index,
        }
    }

    pub const fn command(&self) -> GbaGameBoyPlayerJoybusCommand {
        self.command
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn response(&self) -> GbaGameBoyPlayerJoybusResponse {
        self.response
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate {
    GameBoyPlayer(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate),
}

impl From<HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate> for HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate {
    fn from(applied_joybus_packet_update: HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate) -> Self {
        Self::GameBoyPlayer(applied_joybus_packet_update)
    }
}

impl HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate {
    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(applied_joybus_packet_update) => applied_joybus_packet_update.session_step_index(),
        }
    }

    pub const fn console_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(applied_joybus_packet_update) => applied_joybus_packet_update.console_index(),
        }
    }

    pub const fn command(&self) -> GbaGameBoyPlayerJoybusCommand {
        match self {
            Self::GameBoyPlayer(applied_joybus_packet_update) => applied_joybus_packet_update.command(),
        }
    }

    pub const fn response(&self) -> GbaGameBoyPlayerJoybusResponse {
        match self {
            Self::GameBoyPlayer(applied_joybus_packet_update) => applied_joybus_packet_update.response(),
        }
    }
}
