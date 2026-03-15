use std::fs;

use common_errors::DolrusError;
use emulation_gba_loader::GbaProgramLoadRequest;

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

    pub fn has_program_load_files(&self) -> bool {
        self.machine_program_load_files
            .iter()
            .any(HeadlessGbaMachineProgramLoadFiles::has_boot_media)
    }

    pub fn highest_configured_console_index(&self) -> Option<usize> {
        self.machine_program_load_files
            .iter()
            .rposition(HeadlessGbaMachineProgramLoadFiles::has_boot_media)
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
                    .has_boot_media()
                    .then_some(console_index)
            })
        {
            return Err(DolrusError::new(format!(
                "app-headless expected --gba-count to include GBA console {first_out_of_range_console_index} because media files were configured for it"
            )));
        }

        let missing_console_indices = (0..machine_count)
            .filter(|console_index| match self.machine_program_load_files.get(*console_index) {
                Some(machine_program_load_files) => !machine_program_load_files.has_boot_media(),
                None => true,
            })
            .collect::<Vec<_>>();

        if !missing_console_indices.is_empty() {
            return Err(DolrusError::new(format!(
                "app-headless requires at least one BIOS, cartridge ROM, or multiboot file for every configured GBA console when media loading is requested; missing console indices: {}",
                format_console_index_list(&missing_console_indices)
            )));
        }

        Ok(())
    }

    pub fn load_program_requests(
        &self,
        machine_count: usize,
    ) -> Result<Vec<HeadlessOwnedGbaProgramLoadRequest>, DolrusError> {
        self.validate_for_machine_count(machine_count)?;

        (0..machine_count)
            .map(|console_index| {
                self.machine_program_load_files
                    .get(console_index)
                    .ok_or_else(|| DolrusError::new(format!("app-headless expected configured media files for GBA console {console_index}")))?
                    .load_program_request(console_index)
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

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessOwnedGbaProgramLoadRequest {
    bios_bytes: Option<Vec<u8>>,
    cartridge_rom_bytes: Option<Vec<u8>>,
    multiboot_ewram_payload_bytes: Option<Vec<u8>>,
}

impl HeadlessOwnedGbaProgramLoadRequest {
    pub fn as_program_load_request(&self) -> GbaProgramLoadRequest<'_> {
        let mut load_request = GbaProgramLoadRequest::new();

        if let Some(bios_bytes) = &self.bios_bytes {
            load_request = load_request.with_bios_bytes(bios_bytes);
        }
        if let Some(cartridge_rom_bytes) = &self.cartridge_rom_bytes {
            load_request = load_request.with_cartridge_rom_bytes(cartridge_rom_bytes);
        }
        if let Some(multiboot_ewram_payload_bytes) = &self.multiboot_ewram_payload_bytes {
            load_request = load_request.with_multiboot_ewram_payload_bytes(multiboot_ewram_payload_bytes);
        }

        load_request
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct HeadlessGbaMachineProgramLoadFiles {
    bios_file_path: Option<String>,
    cartridge_rom_file_path: Option<String>,
    multiboot_ewram_payload_file_path: Option<String>,
}

impl HeadlessGbaMachineProgramLoadFiles {
    fn has_boot_media(&self) -> bool {
        self.bios_file_path.is_some() || self.cartridge_rom_file_path.is_some() || self.multiboot_ewram_payload_file_path.is_some()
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

    fn load_program_request(
        &self,
        console_index: usize,
    ) -> Result<HeadlessOwnedGbaProgramLoadRequest, DolrusError> {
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
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum HeadlessGbaProgramLoadFileKind {
    Bios,
    CartridgeRom,
    MultibootEwramPayload,
}

impl HeadlessGbaProgramLoadFileKind {
    const fn display_name(self) -> &'static str {
        match self {
            Self::Bios => "BIOS file",
            Self::CartridgeRom => "cartridge ROM file",
            Self::MultibootEwramPayload => "multiboot EWRAM payload file",
        }
    }

    const fn flag_name(self) -> &'static str {
        match self {
            Self::Bios => "--bios-file",
            Self::CartridgeRom => "--cartridge-rom-file",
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

fn format_console_index_list(console_indices: &[usize]) -> String {
    console_indices
        .iter()
        .map(|console_index| console_index.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::HeadlessGbaLinkedSessionProgramLoadFiles;

    #[test]
    fn validate_for_machine_count_rejects_sparse_media_configurations() {
        let program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_cartridge_rom_file_path(1, "C:/roms/test.gba")
            .unwrap();

        let validation_error = program_load_files.validate_for_machine_count(2).unwrap_err();

        assert_eq!(
            validation_error.message(),
            "app-headless requires at least one BIOS, cartridge ROM, or multiboot file for every configured GBA console when media loading is requested; missing console indices: 0"
        );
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
}
