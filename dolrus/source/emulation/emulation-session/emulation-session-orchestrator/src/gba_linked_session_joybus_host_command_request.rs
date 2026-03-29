use emulation_gba_link::GbaGameBoyPlayerPendingJoybusHostCommand;
use emulation_session_types::ConsoleHandle;

use crate::GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaLinkedSessionJoybusHostCommandRequest {
    GameBoyPlayer(GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest),
}

impl GbaLinkedSessionJoybusHostCommandRequest {
    pub const fn from_pending_command(
        console_handle: ConsoleHandle,
        pending_command: GbaGameBoyPlayerPendingJoybusHostCommand,
    ) -> Self {
        Self::GameBoyPlayer(GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(
            console_handle,
            pending_command,
        ))
    }

    pub const fn console_handle(&self) -> ConsoleHandle {
        match self {
            Self::GameBoyPlayer(request) => request.console_handle(),
        }
    }

    pub const fn pending_command(&self) -> GbaGameBoyPlayerPendingJoybusHostCommand {
        match self {
            Self::GameBoyPlayer(request) => request.pending_command(),
        }
    }

    pub fn console_index(&self) -> usize {
        usize::from(self.console_handle().console_index)
    }

    pub fn as_game_boy_player(&self) -> Option<GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest> {
        match self {
            Self::GameBoyPlayer(request) => Some(*request),
        }
    }
}

impl From<GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest> for GbaLinkedSessionJoybusHostCommandRequest {
    fn from(request: GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest) -> Self {
        Self::GameBoyPlayer(request)
    }
}
