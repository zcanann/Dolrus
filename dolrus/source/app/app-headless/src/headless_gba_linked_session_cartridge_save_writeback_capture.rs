use emulation_gba_loader::GbaProgramLoadReport;

use crate::headless_gba_linked_session_machine_media_snapshot::{
    HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot, HeadlessGbaLinkedSessionMachineMediaSnapshot,
};
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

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

    pub fn machine_load_report(&self) -> Option<&GbaProgramLoadReport> {
        self.machine_media_snapshot.machine_load_report()
    }

    pub const fn machine_media_provenance(&self) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.machine_media_snapshot.machine_media_provenance()
    }

    pub fn cartridge_rom_source_path(&self) -> Option<&str> {
        self.machine_media_snapshot.cartridge_rom_source_path()
    }

    pub const fn machine_cartridge_hardware_snapshot(&self) -> Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot> {
        self.machine_media_snapshot
            .machine_cartridge_hardware_snapshot()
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
