use emulation_gba_loader::GbaProgramLoadReport;

use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionAppliedProgramLoadUpdate {
    session_step_index: usize,
    console_index: usize,
    machine_load_report: GbaProgramLoadReport,
    machine_media_provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
    cartridge_rom_source_path: Option<String>,
}

impl HeadlessGbaLinkedSessionAppliedProgramLoadUpdate {
    pub fn new(
        session_step_index: usize,
        console_index: usize,
        machine_load_report: GbaProgramLoadReport,
        machine_media_provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
        cartridge_rom_source_path: Option<String>,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
            machine_load_report,
            machine_media_provenance,
            cartridge_rom_source_path,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn machine_load_report(&self) -> &GbaProgramLoadReport {
        &self.machine_load_report
    }

    pub const fn machine_media_provenance(&self) -> HeadlessGbaLinkedSessionProgramMediaProvenance {
        self.machine_media_provenance
    }

    pub fn cartridge_rom_source_path(&self) -> Option<&str> {
        self.cartridge_rom_source_path.as_deref()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionAppliedProgramClearUpdate {
    session_step_index: usize,
    console_index: usize,
}

impl HeadlessGbaLinkedSessionAppliedProgramClearUpdate {
    pub const fn new(
        session_step_index: usize,
        console_index: usize,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionAppliedProgramUpdate {
    Load(HeadlessGbaLinkedSessionAppliedProgramLoadUpdate),
    Clear(HeadlessGbaLinkedSessionAppliedProgramClearUpdate),
}

impl From<HeadlessGbaLinkedSessionAppliedProgramLoadUpdate> for HeadlessGbaLinkedSessionAppliedProgramUpdate {
    fn from(applied_program_load_update: HeadlessGbaLinkedSessionAppliedProgramLoadUpdate) -> Self {
        Self::Load(applied_program_load_update)
    }
}

impl From<HeadlessGbaLinkedSessionAppliedProgramClearUpdate> for HeadlessGbaLinkedSessionAppliedProgramUpdate {
    fn from(applied_program_clear_update: HeadlessGbaLinkedSessionAppliedProgramClearUpdate) -> Self {
        Self::Clear(applied_program_clear_update)
    }
}

impl HeadlessGbaLinkedSessionAppliedProgramUpdate {
    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::Load(applied_program_load_update) => applied_program_load_update.session_step_index(),
            Self::Clear(applied_program_clear_update) => applied_program_clear_update.session_step_index(),
        }
    }

    pub const fn console_index(&self) -> usize {
        match self {
            Self::Load(applied_program_load_update) => applied_program_load_update.console_index(),
            Self::Clear(applied_program_clear_update) => applied_program_clear_update.console_index(),
        }
    }
}
