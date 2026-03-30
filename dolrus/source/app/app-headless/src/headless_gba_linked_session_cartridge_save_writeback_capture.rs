use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback {
    console_index: usize,
    session_step_index: usize,
    machine_media_provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
    cartridge_rom_source_path: Option<String>,
    output_file_path: String,
    save_bytes: Vec<u8>,
}

impl HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback {
    pub(crate) fn new(
        console_index: usize,
        session_step_index: usize,
        machine_media_provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
        cartridge_rom_source_path: Option<String>,
        output_file_path: String,
        save_bytes: Vec<u8>,
    ) -> Self {
        Self {
            console_index,
            session_step_index,
            machine_media_provenance,
            cartridge_rom_source_path,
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

    pub const fn machine_media_provenance(&self) -> HeadlessGbaLinkedSessionProgramMediaProvenance {
        self.machine_media_provenance
    }

    pub fn cartridge_rom_source_path(&self) -> Option<&str> {
        self.cartridge_rom_source_path.as_deref()
    }

    pub fn output_file_path(&self) -> &str {
        &self.output_file_path
    }

    pub fn save_bytes(&self) -> &[u8] {
        &self.save_bytes
    }
}
