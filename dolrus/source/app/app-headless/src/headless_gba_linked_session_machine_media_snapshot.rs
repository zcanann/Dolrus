use emulation_gba_loader::GbaProgramLoadReport;

use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionMachineMediaSnapshot {
    machine_load_report: Option<GbaProgramLoadReport>,
    machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
    cartridge_rom_source_path: Option<String>,
}

impl HeadlessGbaLinkedSessionMachineMediaSnapshot {
    pub(crate) fn new(
        machine_load_report: Option<GbaProgramLoadReport>,
        machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
        cartridge_rom_source_path: Option<String>,
    ) -> Self {
        Self {
            machine_load_report,
            machine_media_provenance,
            cartridge_rom_source_path,
        }
    }

    pub fn machine_load_report(&self) -> Option<&GbaProgramLoadReport> {
        self.machine_load_report.as_ref()
    }

    pub const fn machine_media_provenance(&self) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.machine_media_provenance
    }

    pub fn cartridge_rom_source_path(&self) -> Option<&str> {
        self.cartridge_rom_source_path.as_deref()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionFinalMachineMediaView<'a> {
    console_index: usize,
    machine_media_snapshot: &'a HeadlessGbaLinkedSessionMachineMediaSnapshot,
}

impl<'a> HeadlessGbaLinkedSessionFinalMachineMediaView<'a> {
    pub(crate) const fn new(
        console_index: usize,
        machine_media_snapshot: &'a HeadlessGbaLinkedSessionMachineMediaSnapshot,
    ) -> Self {
        Self {
            console_index,
            machine_media_snapshot,
        }
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub fn machine_load_report(&self) -> Option<&'a GbaProgramLoadReport> {
        self.machine_media_snapshot.machine_load_report()
    }

    pub const fn machine_media_provenance(&self) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.machine_media_snapshot.machine_media_provenance()
    }

    pub fn cartridge_rom_source_path(&self) -> Option<&'a str> {
        self.machine_media_snapshot.cartridge_rom_source_path()
    }
}
