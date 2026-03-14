use crate::{console_kind::ConsoleKind, session_id::SessionId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConsoleHandle {
    pub session_id: SessionId,
    pub console_index: u8,
    pub console_kind: ConsoleKind,
}

impl ConsoleHandle {
    pub fn new(
        session_id: SessionId,
        console_index: u8,
        console_kind: ConsoleKind,
    ) -> Self {
        Self {
            session_id,
            console_index,
            console_kind,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{console_kind::ConsoleKind, session_id::SessionId};

    use super::ConsoleHandle;

    #[test]
    fn stores_session_and_console_identity() {
        let console_handle = ConsoleHandle::new(SessionId(7), 2, ConsoleKind::GameBoyAdvance);

        assert_eq!(console_handle.session_id, SessionId(7));
        assert_eq!(console_handle.console_index, 2);
        assert_eq!(console_handle.console_kind, ConsoleKind::GameBoyAdvance);
    }
}
