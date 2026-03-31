use std::collections::BTreeMap;
use std::fs;

use common_errors::DolrusError;

use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_update_script::{
    HeadlessGbaLinkedSessionProgramClearStep, HeadlessGbaLinkedSessionProgramLoadStep, HeadlessGbaLinkedSessionProgramQueueEReaderScanCardsStep,
    HeadlessGbaLinkedSessionProgramUpdateScript,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionProgramUpdateFiles {
    step_file_updates: BTreeMap<(usize, usize), HeadlessGbaMachineProgramUpdateFiles>,
}

impl HeadlessGbaLinkedSessionProgramUpdateFiles {
    pub fn with_bios_file_path_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
        bios_file_path: impl Into<String>,
    ) -> Result<Self, DolrusError> {
        self.set_file_path(console_index, session_step_index, HeadlessGbaProgramLoadFileKind::Bios, bios_file_path.into())?;
        Ok(self)
    }

    pub fn with_cartridge_rom_file_path_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
        cartridge_rom_file_path: impl Into<String>,
    ) -> Result<Self, DolrusError> {
        self.set_file_path(
            console_index,
            session_step_index,
            HeadlessGbaProgramLoadFileKind::CartridgeRom,
            cartridge_rom_file_path.into(),
        )?;
        Ok(self)
    }

    pub fn with_cartridge_save_file_path_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
        cartridge_save_file_path: impl Into<String>,
    ) -> Result<Self, DolrusError> {
        self.set_file_path(
            console_index,
            session_step_index,
            HeadlessGbaProgramLoadFileKind::CartridgeSave,
            cartridge_save_file_path.into(),
        )?;
        Ok(self)
    }

    pub fn with_multiboot_ewram_payload_file_path_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
        multiboot_ewram_payload_file_path: impl Into<String>,
    ) -> Result<Self, DolrusError> {
        self.set_file_path(
            console_index,
            session_step_index,
            HeadlessGbaProgramLoadFileKind::MultibootEwramPayload,
            multiboot_ewram_payload_file_path.into(),
        )?;
        Ok(self)
    }

    pub fn with_e_reader_scan_card_file_path_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
        e_reader_scan_card_file_path: impl Into<String>,
    ) -> Result<Self, DolrusError> {
        let e_reader_scan_card_file_path = e_reader_scan_card_file_path.into();
        if e_reader_scan_card_file_path.is_empty() {
            return Err(DolrusError::new(format!(
                "app-headless expected a path after --e-reader-scan-card-file-step for GBA console {console_index} at session step {session_step_index}"
            )));
        }

        let step_files = self
            .step_file_updates
            .entry((session_step_index, console_index))
            .or_default();
        if step_files.clear_program {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }
        step_files
            .e_reader_scan_card_file_paths
            .push(e_reader_scan_card_file_path);
        Ok(self)
    }

    pub fn with_clear_program_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<Self, DolrusError> {
        let step_files = self
            .step_file_updates
            .entry((session_step_index, console_index))
            .or_default();
        step_files.set_clear_program(console_index, session_step_index)?;
        Ok(self)
    }

    pub fn highest_configured_console_index(&self) -> Option<usize> {
        self.step_file_updates
            .keys()
            .map(|(_, console_index)| *console_index)
            .max()
    }

    pub fn final_program_has_cartridge_rom_file_for_console(
        &self,
        console_index: usize,
    ) -> Option<bool> {
        let mut final_program_has_cartridge_rom = None;
        for ((_, configured_console_index), machine_program_update_files) in &self.step_file_updates {
            if *configured_console_index != console_index {
                continue;
            }

            final_program_has_cartridge_rom =
                machine_program_update_files.effective_optional_cartridge_rom_presence_after_update(final_program_has_cartridge_rom);
        }

        final_program_has_cartridge_rom
    }

    pub fn validate_for_machine_count(
        &self,
        machine_count: usize,
    ) -> Result<(), DolrusError> {
        for ((session_step_index, console_index), machine_program_update_files) in &self.step_file_updates {
            if *console_index >= machine_count {
                return Err(DolrusError::new(format!(
                    "app-headless expected --gba-count to include GBA console {console_index} because a program update was configured for session step {session_step_index}"
                )));
            }

            machine_program_update_files.validate_dependencies(*console_index, *session_step_index)?;
        }

        Ok(())
    }

    pub fn validate_against_program_media(
        &self,
        program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    ) -> Result<(), DolrusError> {
        let Some(highest_console_index) = self.highest_configured_console_index() else {
            return Ok(());
        };

        for console_index in 0..=highest_console_index {
            let mut program_has_cartridge_rom = program_load_files.has_cartridge_rom_file_for_console(console_index);

            for ((session_step_index, configured_console_index), machine_program_update_files) in &self.step_file_updates {
                if *configured_console_index != console_index {
                    continue;
                }

                if machine_program_update_files.requires_existing_cartridge_rom() && !program_has_cartridge_rom {
                    return Err(DolrusError::new(format!(
                        "app-headless expected GBA console {console_index} to already have a cartridge ROM before session step {session_step_index} when an e-reader scan card file was configured without a same-step cartridge ROM replacement"
                    )));
                }

                program_has_cartridge_rom = machine_program_update_files.effective_cartridge_rom_presence_after_update(program_has_cartridge_rom);
            }
        }

        Ok(())
    }

    pub fn load_program_update_script(
        &self,
        machine_count: usize,
    ) -> Result<HeadlessGbaLinkedSessionProgramUpdateScript, DolrusError> {
        self.validate_for_machine_count(machine_count)?;

        let mut program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default();
        for ((session_step_index, console_index), machine_program_update_files) in &self.step_file_updates {
            program_update_script =
                program_update_script.with_program_update_step(machine_program_update_files.load_program_update_step(*console_index, *session_step_index)?)?;
        }

        Ok(program_update_script)
    }

    fn set_file_path(
        &mut self,
        console_index: usize,
        session_step_index: usize,
        file_kind: HeadlessGbaProgramLoadFileKind,
        file_path: String,
    ) -> Result<(), DolrusError> {
        if file_path.is_empty() {
            return Err(DolrusError::new(format!(
                "app-headless expected a path after {} for GBA console {console_index} at session step {session_step_index}",
                file_kind.step_flag_name()
            )));
        }

        let step_files = self
            .step_file_updates
            .entry((session_step_index, console_index))
            .or_default();
        step_files.set_file_path(console_index, session_step_index, file_kind, file_path)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct HeadlessGbaMachineProgramUpdateFiles {
    bios_file_path: Option<String>,
    cartridge_rom_file_path: Option<String>,
    cartridge_save_file_path: Option<String>,
    e_reader_scan_card_file_paths: Vec<String>,
    multiboot_ewram_payload_file_path: Option<String>,
    clear_program: bool,
}

impl HeadlessGbaMachineProgramUpdateFiles {
    fn has_boot_media(&self) -> bool {
        self.bios_file_path.is_some() || self.cartridge_rom_file_path.is_some() || self.multiboot_ewram_payload_file_path.is_some()
    }

    fn has_program_load_files(&self) -> bool {
        self.has_boot_media() || self.cartridge_save_file_path.is_some() || !self.e_reader_scan_card_file_paths.is_empty()
    }

    fn set_file_path(
        &mut self,
        console_index: usize,
        session_step_index: usize,
        file_kind: HeadlessGbaProgramLoadFileKind,
        file_path: String,
    ) -> Result<(), DolrusError> {
        if self.clear_program {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }

        let target_file_path = match file_kind {
            HeadlessGbaProgramLoadFileKind::Bios => &mut self.bios_file_path,
            HeadlessGbaProgramLoadFileKind::CartridgeRom => &mut self.cartridge_rom_file_path,
            HeadlessGbaProgramLoadFileKind::CartridgeSave => &mut self.cartridge_save_file_path,
            HeadlessGbaProgramLoadFileKind::EReaderScanCard => {
                return Err(DolrusError::new(format!(
                    "app-headless expected {} entries to be appended directly for GBA console {console_index} at session step {session_step_index}",
                    file_kind.display_name()
                )));
            }
            HeadlessGbaProgramLoadFileKind::MultibootEwramPayload => &mut self.multiboot_ewram_payload_file_path,
        };

        if target_file_path.is_some() {
            return Err(DolrusError::new(format!(
                "app-headless received multiple {} entries for GBA console {console_index} at session step {session_step_index}",
                file_kind.display_name()
            )));
        }

        *target_file_path = Some(file_path);
        Ok(())
    }

    fn set_clear_program(
        &mut self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<(), DolrusError> {
        if self.clear_program || self.has_program_load_files() {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }

        self.clear_program = true;
        Ok(())
    }

    fn validate_dependencies(
        &self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<(), DolrusError> {
        if self.clear_program {
            return Ok(());
        }

        if self.cartridge_save_file_path.is_some() && self.cartridge_rom_file_path.is_none() {
            return Err(DolrusError::new(format!(
                "app-headless expected a cartridge ROM file for GBA console {console_index} at session step {session_step_index} when a cartridge save file was configured"
            )));
        }
        if !self.e_reader_scan_card_file_paths.is_empty() && self.cartridge_rom_file_path.is_none() && self.has_non_queue_program_replacement_files() {
            return Err(DolrusError::new(format!(
                "app-headless expected a cartridge ROM file for GBA console {console_index} at session step {session_step_index} when an e-reader scan card file was configured"
            )));
        }

        Ok(())
    }

    fn load_program_update_step(
        &self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateStep, DolrusError> {
        self.validate_dependencies(console_index, session_step_index)?;

        if self.clear_program {
            return Ok(HeadlessGbaLinkedSessionProgramClearStep::new(console_index, session_step_index).into());
        }
        if self.is_queue_only_e_reader_scan_card_update() {
            return Ok(HeadlessGbaLinkedSessionProgramQueueEReaderScanCardsStep::new(
                console_index,
                session_step_index,
                self.load_queued_e_reader_scan_card_bytes(console_index, session_step_index)?,
            )
            .into());
        }

        let mut load_request = HeadlessOwnedGbaProgramLoadRequest::new();
        if let Some(bios_file_path) = &self.bios_file_path {
            load_request = load_request.with_bios_bytes(read_program_load_file(
                console_index,
                session_step_index,
                HeadlessGbaProgramLoadFileKind::Bios,
                bios_file_path,
            )?);
        }
        if let Some(cartridge_rom_file_path) = &self.cartridge_rom_file_path {
            load_request = load_request.with_cartridge_rom_bytes(read_program_load_file(
                console_index,
                session_step_index,
                HeadlessGbaProgramLoadFileKind::CartridgeRom,
                cartridge_rom_file_path,
            )?);
            load_request = load_request.with_cartridge_rom_source_path(cartridge_rom_file_path.clone());
        }
        if let Some(cartridge_save_file_path) = &self.cartridge_save_file_path {
            load_request = load_request.with_cartridge_save_bytes(read_program_load_file(
                console_index,
                session_step_index,
                HeadlessGbaProgramLoadFileKind::CartridgeSave,
                cartridge_save_file_path,
            )?);
        }
        if !self.e_reader_scan_card_file_paths.is_empty() {
            let queued_e_reader_scan_card_bytes = self.load_queued_e_reader_scan_card_bytes(console_index, session_step_index)?;
            load_request = load_request.with_queued_e_reader_scan_card_bytes(queued_e_reader_scan_card_bytes);
        }
        if let Some(multiboot_ewram_payload_file_path) = &self.multiboot_ewram_payload_file_path {
            load_request = load_request.with_multiboot_ewram_payload_bytes(read_program_load_file(
                console_index,
                session_step_index,
                HeadlessGbaProgramLoadFileKind::MultibootEwramPayload,
                multiboot_ewram_payload_file_path,
            )?);
        }

        if load_request.is_empty() {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }

        Ok(HeadlessGbaLinkedSessionProgramLoadStep::new(console_index, session_step_index, load_request).into())
    }

    fn has_non_queue_program_replacement_files(&self) -> bool {
        self.bios_file_path.is_some() || self.cartridge_save_file_path.is_some() || self.multiboot_ewram_payload_file_path.is_some()
    }

    fn is_queue_only_e_reader_scan_card_update(&self) -> bool {
        !self.e_reader_scan_card_file_paths.is_empty()
            && self.bios_file_path.is_none()
            && self.cartridge_rom_file_path.is_none()
            && self.cartridge_save_file_path.is_none()
            && self.multiboot_ewram_payload_file_path.is_none()
    }

    fn requires_existing_cartridge_rom(&self) -> bool {
        self.is_queue_only_e_reader_scan_card_update()
    }

    fn effective_cartridge_rom_presence_after_update(
        &self,
        program_has_cartridge_rom: bool,
    ) -> bool {
        self.effective_optional_cartridge_rom_presence_after_update(Some(program_has_cartridge_rom))
            .unwrap_or(program_has_cartridge_rom)
    }

    fn effective_optional_cartridge_rom_presence_after_update(
        &self,
        program_has_cartridge_rom: Option<bool>,
    ) -> Option<bool> {
        if self.clear_program {
            return Some(false);
        }
        if self.is_queue_only_e_reader_scan_card_update() {
            return program_has_cartridge_rom;
        }
        if self.has_program_load_files() {
            return Some(self.cartridge_rom_file_path.is_some());
        }

        program_has_cartridge_rom
    }

    fn load_queued_e_reader_scan_card_bytes(
        &self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<Vec<Vec<u8>>, DolrusError> {
        self.e_reader_scan_card_file_paths
            .iter()
            .map(|e_reader_scan_card_file_path| {
                read_program_load_file(
                    console_index,
                    session_step_index,
                    HeadlessGbaProgramLoadFileKind::EReaderScanCard,
                    e_reader_scan_card_file_path,
                )
            })
            .collect()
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

    const fn step_flag_name(self) -> &'static str {
        match self {
            Self::Bios => "--bios-file-step",
            Self::CartridgeRom => "--cartridge-rom-file-step",
            Self::CartridgeSave => "--cartridge-save-file-step",
            Self::EReaderScanCard => "--e-reader-scan-card-file-step",
            Self::MultibootEwramPayload => "--multiboot-ewram-file-step",
        }
    }
}

fn duplicate_program_update_error(
    console_index: usize,
    session_step_index: usize,
) -> DolrusError {
    DolrusError::new(format!(
        "app-headless already has a program update for GBA console {console_index} at session step {session_step_index}"
    ))
}

fn read_program_load_file(
    console_index: usize,
    session_step_index: usize,
    file_kind: HeadlessGbaProgramLoadFileKind,
    file_path: &str,
) -> Result<Vec<u8>, DolrusError> {
    fs::read(file_path).map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not read the {} for GBA console {console_index} at session step {session_step_index} from '{}': {error}",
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

    use super::HeadlessGbaLinkedSessionProgramUpdateFiles;
    use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;

    #[test]
    fn load_program_update_script_orders_steps_by_session_step_then_console() {
        let temporary_directory = create_temporary_media_directory("program-update-order");
        let first_payload_file_path = temporary_directory.join("first.mb");
        let second_payload_file_path = temporary_directory.join("second.mb");

        fs::write(&first_payload_file_path, [0x01, 0x02, 0x03, 0x04]).unwrap();
        fs::write(&second_payload_file_path, [0x05, 0x06, 0x07, 0x08]).unwrap();

        let program_update_script = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_multiboot_ewram_payload_file_path_step(1, 2, first_payload_file_path.display().to_string())
            .unwrap()
            .with_clear_program_step(0, 1)
            .unwrap()
            .with_multiboot_ewram_payload_file_path_step(0, 2, second_payload_file_path.display().to_string())
            .unwrap()
            .load_program_update_script(2)
            .unwrap();

        assert_eq!(program_update_script.program_update_steps().len(), 3);
        assert_eq!(program_update_script.program_update_steps()[0].session_step_index(), 1);
        assert_eq!(program_update_script.program_update_steps()[0].console_index(), 0);
        assert_eq!(program_update_script.program_update_steps()[1].session_step_index(), 2);
        assert_eq!(program_update_script.program_update_steps()[1].console_index(), 0);
        assert_eq!(program_update_script.program_update_steps()[2].session_step_index(), 2);
        assert_eq!(program_update_script.program_update_steps()[2].console_index(), 1);

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn with_clear_program_step_rejects_same_console_and_step_as_media_load_files() {
        let error = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_clear_program_step(0, 1)
            .unwrap()
            .with_multiboot_ewram_payload_file_path_step(0, 1, "C:/roms/payload.mb")
            .unwrap_err();

        assert_eq!(error.message(), "app-headless already has a program update for GBA console 0 at session step 1");
    }

    #[test]
    fn load_program_update_script_rejects_save_files_without_matching_rom_files() {
        let temporary_directory = create_temporary_media_directory("program-update-save-without-rom");
        let cartridge_save_file_path = temporary_directory.join("test.sav");

        fs::write(&cartridge_save_file_path, [0xA5; 32]).unwrap();

        let error = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_cartridge_save_file_path_step(0, 1, cartridge_save_file_path.display().to_string())
            .unwrap()
            .load_program_update_script(1)
            .unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless expected a cartridge ROM file for GBA console 0 at session step 1 when a cartridge save file was configured"
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn final_program_has_cartridge_rom_file_for_console_tracks_the_last_update_for_each_console() {
        let program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_cartridge_rom_file_path_step(0, 1, "C:/roms/first.gba")
            .unwrap()
            .with_multiboot_ewram_payload_file_path_step(0, 2, "C:/roms/replace.mb")
            .unwrap()
            .with_clear_program_step(1, 3)
            .unwrap()
            .with_cartridge_rom_file_path_step(2, 4, "C:/roms/second.gba")
            .unwrap();

        assert_eq!(program_update_files.final_program_has_cartridge_rom_file_for_console(0), Some(false));
        assert_eq!(program_update_files.final_program_has_cartridge_rom_file_for_console(1), Some(false));
        assert_eq!(program_update_files.final_program_has_cartridge_rom_file_for_console(2), Some(true));
        assert_eq!(program_update_files.final_program_has_cartridge_rom_file_for_console(3), None);
    }

    #[test]
    fn load_program_update_script_reads_repeatable_e_reader_scan_card_files() {
        let temporary_directory = create_temporary_media_directory("program-update-e-reader-scan-cards");
        let cartridge_rom_file_path = temporary_directory.join("ereader.gba");
        let first_scan_card_file_path = temporary_directory.join("card-0.raw");
        let second_scan_card_file_path = temporary_directory.join("card-1.raw");

        fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&first_scan_card_file_path, [0x12, 0x34, 0x56]).unwrap();
        fs::write(&second_scan_card_file_path, [0x78, 0x9A]).unwrap();

        let program_update_script = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_cartridge_rom_file_path_step(0, 1, cartridge_rom_file_path.display().to_string())
            .unwrap()
            .with_e_reader_scan_card_file_path_step(0, 1, first_scan_card_file_path.display().to_string())
            .unwrap()
            .with_e_reader_scan_card_file_path_step(0, 1, second_scan_card_file_path.display().to_string())
            .unwrap()
            .load_program_update_script(1)
            .unwrap();

        let queued_e_reader_scan_card_bytes = match &program_update_script.program_update_steps()[0] {
            crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateStep::Load(program_load_step) => program_load_step
                .load_request()
                .as_program_load_request()
                .queued_e_reader_scan_card_bytes()
                .to_vec(),
            crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateStep::QueueEReaderScanCards(_)
            | crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateStep::Clear(_) => {
                panic!("expected a program load step")
            }
        };

        assert_eq!(queued_e_reader_scan_card_bytes, vec![&[0x12, 0x34, 0x56][..], &[0x78, 0x9A][..]]);

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn load_program_update_script_builds_queue_steps_for_e_reader_scan_card_files_without_same_step_rom_files() {
        let temporary_directory = create_temporary_media_directory("program-update-e-reader-without-rom");
        let e_reader_scan_card_file_path = temporary_directory.join("card.raw");

        fs::write(&e_reader_scan_card_file_path, [0x12, 0x34]).unwrap();

        let program_update_script = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_e_reader_scan_card_file_path_step(0, 1, e_reader_scan_card_file_path.display().to_string())
            .unwrap()
            .load_program_update_script(1)
            .unwrap();

        assert_eq!(program_update_script.program_update_steps().len(), 1);
        match &program_update_script.program_update_steps()[0] {
            crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateStep::QueueEReaderScanCards(program_queue_step) => {
                assert_eq!(program_queue_step.console_index(), 0);
                assert_eq!(program_queue_step.session_step_index(), 1);
                assert_eq!(program_queue_step.queued_e_reader_scan_card_bytes(), &[vec![0x12, 0x34]]);
            }
            other_step => panic!("expected a queue-e-reader step, received {other_step:?}"),
        }

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn validate_against_program_media_accepts_queue_only_e_reader_scan_card_steps_after_initial_cartridge_loads() {
        let program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_cartridge_rom_file_path(0, "C:/roms/ereader.gba")
            .unwrap();
        let program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_e_reader_scan_card_file_path_step(0, 1, "C:/roms/card.raw")
            .unwrap();

        program_update_files
            .validate_against_program_media(&program_load_files)
            .unwrap();
    }

    #[test]
    fn validate_against_program_media_rejects_queue_only_e_reader_scan_card_steps_without_loaded_cartridges() {
        let validation_error = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_e_reader_scan_card_file_path_step(0, 1, "C:/roms/card.raw")
            .unwrap()
            .validate_against_program_media(&HeadlessGbaLinkedSessionProgramLoadFiles::default())
            .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "app-headless expected GBA console 0 to already have a cartridge ROM before session step 1 when an e-reader scan card file was configured without a same-step cartridge ROM replacement"
        );
    }

    fn create_temporary_media_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!(
            "dolrus-app-headless-program-update-files-{test_name}-{}-{unique_suffix}",
            std::process::id()
        ));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }
        fs::create_dir_all(&temporary_directory).unwrap();

        temporary_directory
    }
}
