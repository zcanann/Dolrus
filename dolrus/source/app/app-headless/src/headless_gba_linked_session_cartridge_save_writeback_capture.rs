use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineMediaSnapshot;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback {
    console_index: usize,
    session_step_index: usize,
    machine_media_snapshot: HeadlessGbaLinkedSessionMachineMediaSnapshot,
    output_file_path: String,
    save_bytes: Vec<u8>,
}

impl HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback {
    pub(crate) fn new(
        console_index: usize,
        session_step_index: usize,
        machine_media_snapshot: HeadlessGbaLinkedSessionMachineMediaSnapshot,
        output_file_path: String,
        save_bytes: Vec<u8>,
    ) -> Self {
        Self {
            console_index,
            session_step_index,
            machine_media_snapshot,
            output_file_path,
            save_bytes,
        }
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn machine_media_snapshot(&self) -> &HeadlessGbaLinkedSessionMachineMediaSnapshot {
        &self.machine_media_snapshot
    }

    pub fn output_file_path(&self) -> &str {
        &self.output_file_path
    }

    pub fn save_bytes(&self) -> &[u8] {
        &self.save_bytes
    }
}
