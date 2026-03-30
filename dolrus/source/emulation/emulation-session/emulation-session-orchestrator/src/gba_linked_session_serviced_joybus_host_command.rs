use emulation_gba_link::GbaGameBoyPlayerJoybusResponse;

use crate::GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand {
    request: GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
    response: GbaGameBoyPlayerJoybusResponse,
}

impl GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand {
    pub(crate) const fn new(
        request: GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
        response: GbaGameBoyPlayerJoybusResponse,
    ) -> Self {
        Self { request, response }
    }

    pub const fn request(&self) -> GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest {
        self.request
    }

    pub const fn response(&self) -> GbaGameBoyPlayerJoybusResponse {
        self.response
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaLinkedSessionServicedJoybusHostCommand {
    GameBoyPlayer(GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand),
}

impl From<GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand> for GbaLinkedSessionServicedJoybusHostCommand {
    fn from(serviced_command: GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand) -> Self {
        Self::GameBoyPlayer(serviced_command)
    }
}

impl GbaLinkedSessionServicedJoybusHostCommand {
    pub const fn game_boy_player(
        request: GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
        response: GbaGameBoyPlayerJoybusResponse,
    ) -> Self {
        Self::GameBoyPlayer(GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand::new(request, response))
    }
}
