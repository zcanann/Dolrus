use crate::{console_handle::ConsoleHandle, console_kind::ConsoleKind, session_id::SessionId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionTopologySummary {
    session_id: SessionId,
    console_handles: Vec<ConsoleHandle>,
}

impl SessionTopologySummary {
    pub fn new(session_id: SessionId) -> Self {
        Self {
            session_id,
            console_handles: Vec::new(),
        }
    }

    pub fn session_id(&self) -> SessionId {
        self.session_id
    }

    pub fn console_handles(&self) -> &[ConsoleHandle] {
        &self.console_handles
    }

    pub fn attach_console(
        &mut self,
        console_handle: ConsoleHandle,
    ) {
        self.console_handles.push(console_handle);
    }

    pub fn console_count_by_kind(
        &self,
        console_kind: ConsoleKind,
    ) -> usize {
        self.console_handles
            .iter()
            .filter(|console_handle| console_handle.console_kind == console_kind)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use crate::{console_handle::ConsoleHandle, console_kind::ConsoleKind, session_id::SessionId};

    use super::SessionTopologySummary;

    #[test]
    fn tracks_attached_consoles_by_kind() {
        let session_id = SessionId(42);
        let mut topology_summary = SessionTopologySummary::new(session_id);

        topology_summary.attach_console(ConsoleHandle::new(session_id, 0, ConsoleKind::GameCube));
        topology_summary.attach_console(ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance));
        topology_summary.attach_console(ConsoleHandle::new(session_id, 2, ConsoleKind::GameBoyAdvance));

        assert_eq!(topology_summary.session_id(), session_id);
        assert_eq!(topology_summary.console_handles().len(), 3);
        assert_eq!(topology_summary.console_count_by_kind(ConsoleKind::GameCube), 1);
        assert_eq!(topology_summary.console_count_by_kind(ConsoleKind::GameBoyAdvance), 2);
    }
}
