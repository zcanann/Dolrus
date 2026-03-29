use emulation_session_types::ConsoleHandle;

use crate::GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaLinkedSessionJoybusHostCommandRequest {
    GameBoyPlayer(GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest),
}

impl GbaLinkedSessionJoybusHostCommandRequest {
    pub const fn console_handle(&self) -> ConsoleHandle {
        match self {
            Self::GameBoyPlayer(request) => request.console_handle(),
        }
    }

    pub fn console_index(&self) -> usize {
        usize::from(self.console_handle().console_index)
    }
}

impl From<GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest> for GbaLinkedSessionJoybusHostCommandRequest {
    fn from(request: GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest) -> Self {
        Self::GameBoyPlayer(request)
    }
}
