use std::fs;

use common_errors::DolrusError;
use emulation_gba_loader::GbaProgramLoadRequest;

use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionProgramLoadFiles {
    machine_program_load_files: Vec<HeadlessGbaMachineProgramLoadFiles>,
}

impl HeadlessGbaLinkedSessionProgramLoadFiles {
    pub fn with_bios_file_path(
        mut self,
        console_index: usize,
        bios_file_path: impl Into<String>,
    ) -> Result<Self, DolrusError> {
        self.set_file_path(console_index, HeadlessGbaProgramLoadFileKind::Bios, bios_file_path.into())?;
        Ok(self)
    }

    pub fn with_cartridge_rom_file_path(
        mut self,
        console_index: usize,
        cartridge_rom_file_path: impl Into<String>,
    ) -> Result<Self, DolrusError> {
        self.set_file_path(console_index, HeadlessGbaProgramLoadFileKind::CartridgeRom, cartridge_rom_file_path.into())?;
        Ok(self)
    }

    pub fn with_cartridge_save_file_path(
        mut self,
        console_index: usize,
        cartridge_save_file_path: impl Into<String>,
    ) -> Result<Self, DolrusError> {
        self.set_file_path(console_index, HeadlessGbaProgramLoadFileKind::CartridgeSave, cartridge_save_file_path.into())?;
        Ok(self)
    }

    pub fn with_multiboot_ewram_payload_file_path(
        mut self,
        console_index: usize,
        multiboot_ewram_payload_file_path: impl Into<String>,
    ) -> Result<Self, DolrusError> {
        self.set_file_path(
            console_index,
            HeadlessGbaProgramLoadFileKind::MultibootEwramPayload,
            multiboot_ewram_payload_file_path.into(),
        )?;
        Ok(self)
    }

    pub fn with_e_reader_scan_card_file_path(
        mut self,
        console_index: usize,
        e_reader_scan_card_file_path: impl Into<String>,
    ) -> Result<Self, DolrusError> {
        let e_reader_scan_card_file_path = e_reader_scan_card_file_path.into();
        if e_reader_scan_card_file_path.is_empty() {
            return Err(DolrusError::new(format!(
                "app-headless expected a path after --e-reader-scan-card-file for GBA console {console_index}"
            )));
        }

        self.ensure_machine_program_load_files(console_index);
        self.machine_program_load_files[console_index]
            .e_reader_scan_card_file_paths
            .push(e_reader_scan_card_file_path);
        Ok(self)
    }

    pub fn has_program_load_files(&self) -> bool {
        self.machine_program_load_files
            .iter()
            .any(HeadlessGbaMachineProgramLoadFiles::has_program_load_files)
    }

    pub fn highest_configured_console_index(&self) -> Option<usize> {
        self.machine_program_load_files
            .iter()
            .rposition(HeadlessGbaMachineProgramLoadFiles::has_program_load_files)
    }

    pub fn has_program_load_files_for_console(
        &self,
        console_index: usize,
    ) -> bool {
        self.machine_program_load_files
            .get(console_index)
            .is_some_and(HeadlessGbaMachineProgramLoadFiles::has_program_load_files)
    }

    pub fn has_cartridge_rom_file_for_console(
        &self,
        console_index: usize,
    ) -> bool {
        self.machine_program_load_files
            .get(console_index)
            .is_some_and(HeadlessGbaMachineProgramLoadFiles::has_cartridge_rom_file)
    }

    pub fn cartridge_rom_file_path_for_console(
        &self,
        console_index: usize,
    ) -> Option<&str> {
        self.machine_program_load_files
            .get(console_index)
            .and_then(|machine_program_load_files| machine_program_load_files.cartridge_rom_file_path.as_deref())
    }

    pub fn cartridge_save_file_path_for_console(
        &self,
        console_index: usize,
    ) -> Option<&str> {
        self.machine_program_load_files
            .get(console_index)
            .and_then(|machine_program_load_files| machine_program_load_files.cartridge_save_file_path.as_deref())
    }

    pub fn validate_for_machine_count(
        &self,
        machine_count: usize,
    ) -> Result<(), DolrusError> {
        if !self.has_program_load_files() {
            return Ok(());
        }

        if let Some(first_out_of_range_console_index) = self
            .machine_program_load_files
            .iter()
            .enumerate()
            .skip(machine_count)
            .find_map(|(console_index, machine_program_load_files)| {
                machine_program_load_files
                    .has_program_load_files()
                    .then_some(console_index)
            })
        {
            return Err(DolrusError::new(format!(
                "app-headless expected --gba-count to include GBA console {first_out_of_range_console_index} because media files were configured for it"
            )));
        }

        for (console_index, machine_program_load_files) in self
            .machine_program_load_files
            .iter()
            .take(machine_count)
            .enumerate()
        {
            machine_program_load_files.validate_file_dependencies(console_index)?;
        }

        Ok(())
    }

    pub fn load_program_request_slots(
        &self,
        machine_count: usize,
    ) -> Result<Vec<Option<HeadlessOwnedGbaProgramLoadRequest>>, DolrusError> {
        self.validate_for_machine_count(machine_count)?;

        (0..machine_count)
            .map(|console_index| {
                self.machine_program_load_files
                    .get(console_index)
                    .filter(|machine_program_load_files| machine_program_load_files.has_program_load_files())
                    .map(|machine_program_load_files| machine_program_load_files.load_program_request(console_index))
                    .transpose()
            })
            .collect()
    }

    fn set_file_path(
        &mut self,
        console_index: usize,
        file_kind: HeadlessGbaProgramLoadFileKind,
        file_path: String,
    ) -> Result<(), DolrusError> {
        if file_path.is_empty() {
            return Err(DolrusError::new(format!(
                "app-headless expected a path after {} for GBA console {console_index}",
                file_kind.flag_name()
            )));
        }

        self.ensure_machine_program_load_files(console_index);
        self.machine_program_load_files[console_index].set_file_path(console_index, file_kind, file_path)
    }

    fn ensure_machine_program_load_files(
        &mut self,
        console_index: usize,
    ) {
        while self.machine_program_load_files.len() <= console_index {
            self.machine_program_load_files
                .push(HeadlessGbaMachineProgramLoadFiles::default());
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessOwnedGbaProgramLoadRequest {
    bios_bytes: Option<Vec<u8>>,
    cartridge_rom_bytes: Option<Vec<u8>>,
    cartridge_save_bytes: Option<Vec<u8>>,
    cartridge_rom_source_path: Option<String>,
    queued_e_reader_scan_card_bytes: Vec<Vec<u8>>,
    multiboot_ewram_payload_bytes: Option<Vec<u8>>,
    provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
}

impl HeadlessOwnedGbaProgramLoadRequest {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_multiboot_ewram_payload_bytes(multiboot_ewram_payload_bytes: Vec<u8>) -> Self {
        Self {
            bios_bytes: None,
            cartridge_rom_bytes: None,
            cartridge_save_bytes: None,
            cartridge_rom_source_path: None,
            queued_e_reader_scan_card_bytes: Vec::new(),
            multiboot_ewram_payload_bytes: Some(multiboot_ewram_payload_bytes),
            provenance: HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
        }
    }

    pub fn with_bios_bytes(
        mut self,
        bios_bytes: Vec<u8>,
    ) -> Self {
        self.bios_bytes = Some(bios_bytes);
        self
    }

    pub fn with_cartridge_rom_bytes(
        mut self,
        cartridge_rom_bytes: Vec<u8>,
    ) -> Self {
        self.cartridge_rom_bytes = Some(cartridge_rom_bytes);
        self
    }

    pub fn with_cartridge_rom_source_path(
        mut self,
        cartridge_rom_source_path: impl Into<String>,
    ) -> Self {
        self.cartridge_rom_source_path = Some(cartridge_rom_source_path.into());
        self
    }

    pub fn with_cartridge_save_bytes(
        mut self,
        cartridge_save_bytes: Vec<u8>,
    ) -> Self {
        self.cartridge_save_bytes = Some(cartridge_save_bytes);
        self
    }

    pub(crate) fn with_queued_e_reader_scan_card_bytes(
        mut self,
        queued_e_reader_scan_card_bytes: Vec<Vec<u8>>,
    ) -> Self {
        self.queued_e_reader_scan_card_bytes = queued_e_reader_scan_card_bytes;
        self
    }

    pub fn with_multiboot_ewram_payload_bytes(
        mut self,
        multiboot_ewram_payload_bytes: Vec<u8>,
    ) -> Self {
        self.multiboot_ewram_payload_bytes = Some(multiboot_ewram_payload_bytes);
        self
    }

    pub const fn provenance(&self) -> HeadlessGbaLinkedSessionProgramMediaProvenance {
        self.provenance
    }

    pub fn cartridge_rom_source_path(&self) -> Option<&str> {
        self.cartridge_rom_source_path.as_deref()
    }

    pub fn with_provenance(
        mut self,
        provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
    ) -> Self {
        self.provenance = provenance;
        self
    }

    pub fn is_empty(&self) -> bool {
        self.bios_bytes.is_none()
            && self.cartridge_rom_bytes.is_none()
            && self.cartridge_save_bytes.is_none()
            && self.queued_e_reader_scan_card_bytes.is_empty()
            && self.multiboot_ewram_payload_bytes.is_none()
    }

    pub fn as_program_load_request(&self) -> GbaProgramLoadRequest<'_> {
        let mut load_request = GbaProgramLoadRequest::new();

        if let Some(bios_bytes) = &self.bios_bytes {
            load_request = load_request.with_bios_bytes(bios_bytes);
        }
        if let Some(cartridge_rom_bytes) = &self.cartridge_rom_bytes {
            load_request = load_request.with_cartridge_rom_bytes(cartridge_rom_bytes);
        }
        if let Some(cartridge_save_bytes) = &self.cartridge_save_bytes {
            load_request = load_request.with_cartridge_save_bytes(cartridge_save_bytes);
        }
        if !self.queued_e_reader_scan_card_bytes.is_empty() {
            let queued_e_reader_scan_card_bytes = self
                .queued_e_reader_scan_card_bytes
                .iter()
                .map(Vec::as_slice)
                .collect::<Vec<_>>();
            load_request = load_request.with_queued_e_reader_scan_card_bytes(&queued_e_reader_scan_card_bytes);
        }
        if let Some(multiboot_ewram_payload_bytes) = &self.multiboot_ewram_payload_bytes {
            load_request = load_request.with_multiboot_ewram_payload_bytes(multiboot_ewram_payload_bytes);
        }

        load_request
    }
}

impl Default for HeadlessOwnedGbaProgramLoadRequest {
    fn default() -> Self {
        Self {
            bios_bytes: None,
            cartridge_rom_bytes: None,
            cartridge_save_bytes: None,
            cartridge_rom_source_path: None,
            queued_e_reader_scan_card_bytes: Vec::new(),
            multiboot_ewram_payload_bytes: None,
            provenance: HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct HeadlessGbaMachineProgramLoadFiles {
    bios_file_path: Option<String>,
    cartridge_rom_file_path: Option<String>,
    cartridge_save_file_path: Option<String>,
    e_reader_scan_card_file_paths: Vec<String>,
    multiboot_ewram_payload_file_path: Option<String>,
}

impl HeadlessGbaMachineProgramLoadFiles {
    fn has_cartridge_rom_file(&self) -> bool {
        self.cartridge_rom_file_path.is_some()
    }

    fn has_boot_media(&self) -> bool {
        self.bios_file_path.is_some() || self.cartridge_rom_file_path.is_some() || self.multiboot_ewram_payload_file_path.is_some()
    }

    fn has_program_load_files(&self) -> bool {
        self.has_boot_media() || self.cartridge_save_file_path.is_some() || !self.e_reader_scan_card_file_paths.is_empty()
    }

    fn set_file_path(
        &mut self,
        console_index: usize,
        file_kind: HeadlessGbaProgramLoadFileKind,
        file_path: String,
    ) -> Result<(), DolrusError> {
        let target_file_path = match file_kind {
            HeadlessGbaProgramLoadFileKind::Bios => &mut self.bios_file_path,
            HeadlessGbaProgramLoadFileKind::CartridgeRom => &mut self.cartridge_rom_file_path,
            HeadlessGbaProgramLoadFileKind::CartridgeSave => &mut self.cartridge_save_file_path,
            HeadlessGbaProgramLoadFileKind::EReaderScanCard => {
                return Err(DolrusError::new(format!(
                    "app-headless expected {} entries to be appended directly for GBA console {console_index}",
                    file_kind.display_name()
                )));
            }
            HeadlessGbaProgramLoadFileKind::MultibootEwramPayload => &mut self.multiboot_ewram_payload_file_path,
        };

        if target_file_path.is_some() {
            return Err(DolrusError::new(format!(
                "app-headless received multiple {} entries for GBA console {console_index}",
                file_kind.display_name()
            )));
        }

        *target_file_path = Some(file_path);
        Ok(())
    }

    fn validate_file_dependencies(
        &self,
        console_index: usize,
    ) -> Result<(), DolrusError> {
        if self.cartridge_save_file_path.is_some() && self.cartridge_rom_file_path.is_none() {
            return Err(DolrusError::new(format!(
                "app-headless expected a cartridge ROM file for GBA console {console_index} when a cartridge save file was configured"
            )));
        }
        if !self.e_reader_scan_card_file_paths.is_empty() && self.cartridge_rom_file_path.is_none() {
            return Err(DolrusError::new(format!(
                "app-headless expected a cartridge ROM file for GBA console {console_index} when an e-reader scan card file was configured"
            )));
        }

        Ok(())
    }

    fn load_program_request(
        &self,
        console_index: usize,
    ) -> Result<HeadlessOwnedGbaProgramLoadRequest, DolrusError> {
        self.validate_file_dependencies(console_index)?;

        Ok(HeadlessOwnedGbaProgramLoadRequest {
            bios_bytes: self
                .bios_file_path
                .as_ref()
                .map(|bios_file_path| read_program_load_file(console_index, HeadlessGbaProgramLoadFileKind::Bios, bios_file_path))
                .transpose()?,
            cartridge_rom_bytes: self
                .cartridge_rom_file_path
                .as_ref()
                .map(|cartridge_rom_file_path| read_program_load_file(console_index, HeadlessGbaProgramLoadFileKind::CartridgeRom, cartridge_rom_file_path))
                .transpose()?,
            cartridge_save_bytes: self
                .cartridge_save_file_path
                .as_ref()
                .map(|cartridge_save_file_path| read_program_load_file(console_index, HeadlessGbaProgramLoadFileKind::CartridgeSave, cartridge_save_file_path))
                .transpose()?,
            cartridge_rom_source_path: self.cartridge_rom_file_path.clone(),
            queued_e_reader_scan_card_bytes: self
                .e_reader_scan_card_file_paths
                .iter()
                .map(|e_reader_scan_card_file_path| {
                    read_program_load_file(console_index, HeadlessGbaProgramLoadFileKind::EReaderScanCard, e_reader_scan_card_file_path)
                })
                .collect::<Result<Vec<_>, _>>()?,
            multiboot_ewram_payload_bytes: self
                .multiboot_ewram_payload_file_path
                .as_ref()
                .map(|multiboot_ewram_payload_file_path| {
                    read_program_load_file(
                        console_index,
                        HeadlessGbaProgramLoadFileKind::MultibootEwramPayload,
                        multiboot_ewram_payload_file_path,
                    )
                })
                .transpose()?,
            provenance: HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum HeadlessGbaProgramLoadFileKind {
    Bios,
    CartridgeRom,
    CartridgeSave,
    EReaderScanCard,
    MultibootEwramPayload,
}

impl HeadlessGbaProgramLoadFileKind {
    const fn display_name(self) -> &'static str {
        match self {
            Self::Bios => "BIOS file",
            Self::CartridgeRom => "cartridge ROM file",
            Self::CartridgeSave => "cartridge save file",
            Self::EReaderScanCard => "e-reader scan card file",
            Self::MultibootEwramPayload => "multiboot EWRAM payload file",
        }
    }

    const fn flag_name(self) -> &'static str {
        match self {
            Self::Bios => "--bios-file",
            Self::CartridgeRom => "--cartridge-rom-file",
            Self::CartridgeSave => "--cartridge-save-file",
            Self::EReaderScanCard => "--e-reader-scan-card-file",
            Self::MultibootEwramPayload => "--multiboot-ewram-file",
        }
    }
}

fn read_program_load_file(
    console_index: usize,
    file_kind: HeadlessGbaProgramLoadFileKind,
    file_path: &str,
) -> Result<Vec<u8>, DolrusError> {
    fs::read(file_path).map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not read the {} for GBA console {console_index} from '{}': {error}",
            file_kind.display_name(),
            file_path
        ))
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::HeadlessGbaLinkedSessionProgramLoadFiles;

    #[test]
    fn validate_for_machine_count_allows_sparse_media_configurations() {
        let program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_cartridge_rom_file_path(1, "C:/roms/test.gba")
            .unwrap();

        program_load_files.validate_for_machine_count(2).unwrap();
    }

    #[test]
    fn validate_for_machine_count_rejects_duplicate_media_entries() {
        let validation_error = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_bios_file_path(0, "C:/roms/bios-1.bin")
            .unwrap()
            .with_bios_file_path(0, "C:/roms/bios-2.bin")
            .unwrap_err();

        assert_eq!(validation_error.message(), "app-headless received multiple BIOS file entries for GBA console 0");
    }

    #[test]
    fn load_program_request_slots_preserves_blank_console_slots() {
        let temporary_directory = create_temporary_media_directory("program-load-slots");
        let cartridge_rom_file_path = temporary_directory.join("test.gba");

        fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let program_load_slots = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_cartridge_rom_file_path(1, cartridge_rom_file_path.display().to_string())
            .unwrap()
            .load_program_request_slots(2)
            .unwrap();

        assert_eq!(program_load_slots.len(), 2);
        assert!(program_load_slots[0].is_none());
        assert!(program_load_slots[1].is_some());
        assert!(
            program_load_slots[1]
                .as_ref()
                .unwrap()
                .as_program_load_request()
                .cartridge_rom_bytes()
                .is_some()
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn load_program_request_slots_preserves_all_mixed_media_for_a_console() {
        let temporary_directory = create_temporary_media_directory("program-load-mixed-media");
        let bios_file_path = temporary_directory.join("gba_bios.bin");
        let cartridge_rom_file_path = temporary_directory.join("test.gba");
        let cartridge_save_file_path = temporary_directory.join("test.sav");
        let multiboot_ewram_file_path = temporary_directory.join("payload.mb");

        let bios_bytes = vec![0u8; 0x0000_4000];
        let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
        let cartridge_save_bytes = vec![0xA5; 0x0000_8000];
        let multiboot_ewram_payload_bytes = 0xE3A0_0001u32.to_le_bytes();

        fs::write(&bios_file_path, &bios_bytes).unwrap();
        fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();
        fs::write(&cartridge_save_file_path, &cartridge_save_bytes).unwrap();
        fs::write(&multiboot_ewram_file_path, multiboot_ewram_payload_bytes).unwrap();

        let program_load_slots = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_bios_file_path(0, bios_file_path.display().to_string())
            .unwrap()
            .with_cartridge_rom_file_path(0, cartridge_rom_file_path.display().to_string())
            .unwrap()
            .with_cartridge_save_file_path(0, cartridge_save_file_path.display().to_string())
            .unwrap()
            .with_multiboot_ewram_payload_file_path(0, multiboot_ewram_file_path.display().to_string())
            .unwrap()
            .load_program_request_slots(1)
            .unwrap();

        let mixed_media_load_request = program_load_slots[0]
            .as_ref()
            .unwrap()
            .as_program_load_request();

        assert_eq!(program_load_slots.len(), 1);
        assert_eq!(mixed_media_load_request.bios_bytes(), Some(bios_bytes.as_slice()));
        assert_eq!(mixed_media_load_request.cartridge_rom_bytes(), Some(cartridge_rom_bytes.as_slice()));
        assert_eq!(mixed_media_load_request.cartridge_save_bytes(), Some(cartridge_save_bytes.as_slice()));
        assert_eq!(
            mixed_media_load_request.multiboot_ewram_payload_bytes(),
            Some(multiboot_ewram_payload_bytes.as_slice())
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn load_program_request_slots_rejects_cartridge_save_files_without_cartridge_rom_files() {
        let temporary_directory = create_temporary_media_directory("program-load-save-without-rom");
        let cartridge_save_file_path = temporary_directory.join("test.sav");

        fs::write(&cartridge_save_file_path, [0xA5; 32]).unwrap();

        let load_error = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_cartridge_save_file_path(0, cartridge_save_file_path.display().to_string())
            .unwrap()
            .load_program_request_slots(1)
            .unwrap_err();

        assert_eq!(
            load_error.message(),
            "app-headless expected a cartridge ROM file for GBA console 0 when a cartridge save file was configured"
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn load_program_request_slots_reads_repeatable_e_reader_scan_card_files() {
        let temporary_directory = create_temporary_media_directory("program-load-e-reader-scan-cards");
        let cartridge_rom_file_path = temporary_directory.join("ereader.gba");
        let first_scan_card_file_path = temporary_directory.join("card-0.raw");
        let second_scan_card_file_path = temporary_directory.join("card-1.raw");

        let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
        let first_scan_card_bytes = vec![0x12, 0x34, 0x56];
        let second_scan_card_bytes = vec![0x78, 0x9A];

        fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();
        fs::write(&first_scan_card_file_path, &first_scan_card_bytes).unwrap();
        fs::write(&second_scan_card_file_path, &second_scan_card_bytes).unwrap();

        let program_load_slots = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_cartridge_rom_file_path(0, cartridge_rom_file_path.display().to_string())
            .unwrap()
            .with_e_reader_scan_card_file_path(0, first_scan_card_file_path.display().to_string())
            .unwrap()
            .with_e_reader_scan_card_file_path(0, second_scan_card_file_path.display().to_string())
            .unwrap()
            .load_program_request_slots(1)
            .unwrap();

        let load_request = program_load_slots[0]
            .as_ref()
            .unwrap()
            .as_program_load_request();

        assert_eq!(load_request.cartridge_rom_bytes(), Some(cartridge_rom_bytes.as_slice()));
        assert_eq!(
            load_request.queued_e_reader_scan_card_bytes(),
            [
                first_scan_card_bytes.as_slice(),
                second_scan_card_bytes.as_slice()
            ]
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn load_program_request_slots_rejects_e_reader_scan_card_files_without_cartridge_rom_files() {
        let temporary_directory = create_temporary_media_directory("program-load-e-reader-without-rom");
        let e_reader_scan_card_file_path = temporary_directory.join("card.raw");

        fs::write(&e_reader_scan_card_file_path, [0x12, 0x34]).unwrap();

        let load_error = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_e_reader_scan_card_file_path(0, e_reader_scan_card_file_path.display().to_string())
            .unwrap()
            .load_program_request_slots(1)
            .unwrap_err();

        assert_eq!(
            load_error.message(),
            "app-headless expected a cartridge ROM file for GBA console 0 when an e-reader scan card file was configured"
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    fn create_temporary_media_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!("dolrus-app-headless-program-files-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }
        fs::create_dir_all(&temporary_directory).unwrap();

        temporary_directory
    }

    fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; rom_byte_count];

        rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00B3] = 0x00;
        rom_bytes[0x00B4] = 0x00;
        rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
        rom_bytes[0x00BC] = 3;
        rom_bytes[0x00BD] = compute_test_cartridge_complement_check(&rom_bytes);

        rom_bytes
    }

    fn compute_test_cartridge_complement_check(rom_bytes: &[u8]) -> u8 {
        let header_sum = rom_bytes[0x00A0..=0x00BC]
            .iter()
            .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

        0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
    }
}
