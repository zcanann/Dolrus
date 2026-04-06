use std::fs;

use common_errors::DolrusError;

use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_update_script::{
    HeadlessGbaLinkedSessionProgramClearStep, HeadlessGbaLinkedSessionProgramLoadStep, HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep,
    HeadlessGbaLinkedSessionProgramUpdateStep,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct HeadlessGbaMachineProgramUpdateFiles {
    bios_file_path: Option<String>,
    cartridge_rom_file_path: Option<String>,
    cartridge_save_file_path: Option<String>,
    e_reader_scan_card_file_paths: Vec<String>,
    multiboot_ewram_payload_file_path: Option<String>,
    light_sensor_luminance_level: Option<u8>,
    gyro_sensor_sample: Option<u16>,
    tilt_sensor_sample_levels: Option<(u16, u16)>,
    e_reader_scan_enabled: Option<bool>,
    e_reader_scan_height: Option<u16>,
    advance_e_reader_scanline: bool,
    reset_e_reader: bool,
    clear_program: bool,
}

impl HeadlessGbaMachineProgramUpdateFiles {
    pub(crate) fn push_e_reader_scan_card_file_path(
        &mut self,
        console_index: usize,
        session_step_index: usize,
        e_reader_scan_card_file_path: String,
    ) -> Result<(), DolrusError> {
        if self.clear_program {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }

        self.e_reader_scan_card_file_paths
            .push(e_reader_scan_card_file_path);
        Ok(())
    }

    pub(crate) fn set_file_path(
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

    pub(crate) fn set_light_sensor_luminance_level(
        &mut self,
        console_index: usize,
        session_step_index: usize,
        light_sensor_luminance_level: u8,
    ) -> Result<(), DolrusError> {
        if self.clear_program {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }
        if self.light_sensor_luminance_level.is_some() {
            return Err(DolrusError::new(format!(
                "app-headless received multiple light sensor luminance values for GBA console {console_index} at session step {session_step_index}"
            )));
        }

        self.light_sensor_luminance_level = Some(light_sensor_luminance_level);
        Ok(())
    }

    pub(crate) fn set_gyro_sensor_sample(
        &mut self,
        console_index: usize,
        session_step_index: usize,
        gyro_sensor_sample: u16,
    ) -> Result<(), DolrusError> {
        if self.clear_program {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }
        if self.gyro_sensor_sample.is_some() {
            return Err(DolrusError::new(format!(
                "app-headless received multiple gyro sensor samples for GBA console {console_index} at session step {session_step_index}"
            )));
        }

        self.gyro_sensor_sample = Some(gyro_sensor_sample);
        Ok(())
    }

    pub(crate) fn set_tilt_sensor_sample_levels(
        &mut self,
        console_index: usize,
        session_step_index: usize,
        x_sample: u16,
        y_sample: u16,
    ) -> Result<(), DolrusError> {
        if self.clear_program {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }
        if self.tilt_sensor_sample_levels.is_some() {
            return Err(DolrusError::new(format!(
                "app-headless received multiple tilt sensor sample pairs for GBA console {console_index} at session step {session_step_index}"
            )));
        }

        self.tilt_sensor_sample_levels = Some((x_sample, y_sample));
        Ok(())
    }

    pub(crate) fn set_e_reader_scan_enabled(
        &mut self,
        console_index: usize,
        session_step_index: usize,
        scan_enabled: bool,
    ) -> Result<(), DolrusError> {
        if self.clear_program {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }
        if self.e_reader_scan_enabled.is_some() {
            return Err(DolrusError::new(format!(
                "app-headless received multiple e-reader scan enabled values for GBA console {console_index} at session step {session_step_index}"
            )));
        }

        self.e_reader_scan_enabled = Some(scan_enabled);
        Ok(())
    }

    pub(crate) fn set_e_reader_scan_height(
        &mut self,
        console_index: usize,
        session_step_index: usize,
        scan_height: u16,
    ) -> Result<(), DolrusError> {
        if self.clear_program {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }
        if self.e_reader_scan_height.is_some() {
            return Err(DolrusError::new(format!(
                "app-headless received multiple e-reader scan heights for GBA console {console_index} at session step {session_step_index}"
            )));
        }

        self.e_reader_scan_height = Some(scan_height);
        Ok(())
    }

    pub(crate) fn set_advance_e_reader_scanline(
        &mut self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<(), DolrusError> {
        if self.clear_program || self.advance_e_reader_scanline {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }

        self.advance_e_reader_scanline = true;
        Ok(())
    }

    pub(crate) fn set_reset_e_reader(
        &mut self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<(), DolrusError> {
        if self.clear_program || self.reset_e_reader {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }

        self.reset_e_reader = true;
        Ok(())
    }

    pub(crate) fn set_clear_program(
        &mut self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<(), DolrusError> {
        if self.clear_program || self.has_program_load_files() || self.has_cartridge_hardware_updates() {
            return Err(duplicate_program_update_error(console_index, session_step_index));
        }

        self.clear_program = true;
        Ok(())
    }

    pub(crate) fn validate_dependencies(
        &self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<(), DolrusError> {
        if self.clear_program {
            return Ok(());
        }
        if self.has_cartridge_hardware_updates() && self.has_boot_media() {
            return Err(DolrusError::new(format!(
                "app-headless cannot combine cartridge hardware update flags with same-step program load files for GBA console {console_index} at session step {session_step_index}"
            )));
        }

        if self.cartridge_save_file_path.is_some() && self.cartridge_rom_file_path.is_none() && self.has_boot_media() {
            return Err(DolrusError::new(format!(
                "app-headless expected a cartridge ROM file for GBA console {console_index} at session step {session_step_index} when a cartridge save file was configured"
            )));
        }
        if !self.e_reader_scan_card_file_paths.is_empty() && self.cartridge_rom_file_path.is_none() && self.has_boot_media() {
            return Err(DolrusError::new(format!(
                "app-headless expected a cartridge ROM file for GBA console {console_index} at session step {session_step_index} when an e-reader scan card file was configured"
            )));
        }

        Ok(())
    }

    pub(crate) fn load_program_update_step(
        &self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<HeadlessGbaLinkedSessionProgramUpdateStep, DolrusError> {
        self.validate_dependencies(console_index, session_step_index)?;

        if self.clear_program {
            return Ok(HeadlessGbaLinkedSessionProgramClearStep::new(console_index, session_step_index).into());
        }
        if self.updates_only_existing_cartridge_state() {
            let mut program_update_step = HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(
                console_index,
                session_step_index,
                self.load_optional_cartridge_save_bytes(console_index, session_step_index)?,
                self.load_queued_e_reader_scan_card_bytes(console_index, session_step_index)?,
            );
            if let Some(light_sensor_luminance_level) = self.light_sensor_luminance_level {
                program_update_step = program_update_step.with_light_sensor_luminance_level(light_sensor_luminance_level);
            }
            if let Some(gyro_sensor_sample) = self.gyro_sensor_sample {
                program_update_step = program_update_step.with_gyro_sensor_sample(gyro_sensor_sample);
            }
            if let Some((x_sample, y_sample)) = self.tilt_sensor_sample_levels {
                program_update_step = program_update_step.with_tilt_sensor_sample_levels(x_sample, y_sample);
            }
            if let Some(scan_enabled) = self.e_reader_scan_enabled {
                program_update_step = program_update_step.with_e_reader_scan_enabled(scan_enabled);
            }
            if let Some(scan_height) = self.e_reader_scan_height {
                program_update_step = program_update_step.with_e_reader_scan_height(scan_height);
            }
            if self.advance_e_reader_scanline {
                program_update_step = program_update_step.with_e_reader_scanline_advance();
            }
            if self.reset_e_reader {
                program_update_step = program_update_step.with_e_reader_reset();
            }

            return Ok(program_update_step.into());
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

    pub(crate) fn requires_existing_cartridge_rom(&self) -> bool {
        self.updates_only_existing_cartridge_state()
    }

    pub(crate) fn missing_existing_cartridge_rom_error_message(
        &self,
        console_index: usize,
        session_step_index: usize,
    ) -> String {
        match (
            self.cartridge_save_file_path.is_some(),
            !self.e_reader_scan_card_file_paths.is_empty(),
            self.has_cartridge_hardware_updates(),
        ) {
            (true, true, false) => format!(
                "app-headless expected GBA console {console_index} to already have a cartridge ROM before session step {session_step_index} when a cartridge save file or e-reader scan card file was configured without a same-step cartridge ROM replacement"
            ),
            (true, false, false) => format!(
                "app-headless expected GBA console {console_index} to already have a cartridge ROM before session step {session_step_index} when a cartridge save file was configured without a same-step cartridge ROM replacement"
            ),
            (false, true, false) => format!(
                "app-headless expected GBA console {console_index} to already have a cartridge ROM before session step {session_step_index} when an e-reader scan card file was configured without a same-step cartridge ROM replacement"
            ),
            (false, false, true) => format!(
                "app-headless expected GBA console {console_index} to already have a cartridge ROM before session step {session_step_index} when a cartridge hardware update was configured without a same-step cartridge ROM replacement"
            ),
            _ => format!(
                "app-headless expected GBA console {console_index} to already have a cartridge ROM before session step {session_step_index} when cartridge state or hardware updates were configured without a same-step cartridge ROM replacement"
            ),
        }
    }

    pub(crate) fn effective_optional_cartridge_rom_presence_after_update(
        &self,
        program_has_cartridge_rom: Option<bool>,
    ) -> Option<bool> {
        if self.clear_program {
            return Some(false);
        }
        if self.updates_only_existing_cartridge_state() {
            return program_has_cartridge_rom;
        }
        if self.has_program_load_files() {
            return Some(self.cartridge_rom_file_path.is_some());
        }

        program_has_cartridge_rom
    }

    pub(crate) fn effective_cartridge_rom_presence_after_update(
        &self,
        program_has_cartridge_rom: bool,
    ) -> bool {
        self.effective_optional_cartridge_rom_presence_after_update(Some(program_has_cartridge_rom))
            .unwrap_or(program_has_cartridge_rom)
    }

    pub(crate) fn effective_cartridge_rom_file_path_after_update(
        &self,
        cartridge_rom_file_path: Option<String>,
    ) -> Option<String> {
        if self.clear_program {
            return None;
        }
        if self.updates_only_existing_cartridge_state() {
            return cartridge_rom_file_path;
        }
        if self.has_program_load_files() {
            return self.cartridge_rom_file_path.clone();
        }

        cartridge_rom_file_path
    }

    fn has_boot_media(&self) -> bool {
        self.bios_file_path.is_some() || self.cartridge_rom_file_path.is_some() || self.multiboot_ewram_payload_file_path.is_some()
    }

    fn has_program_load_files(&self) -> bool {
        self.has_boot_media() || self.cartridge_save_file_path.is_some() || !self.e_reader_scan_card_file_paths.is_empty()
    }

    fn updates_only_existing_cartridge_state(&self) -> bool {
        !self.clear_program
            && !self.has_boot_media()
            && (self.cartridge_save_file_path.is_some() || !self.e_reader_scan_card_file_paths.is_empty() || self.has_cartridge_hardware_updates())
    }

    fn has_cartridge_hardware_updates(&self) -> bool {
        self.light_sensor_luminance_level.is_some()
            || self.gyro_sensor_sample.is_some()
            || self.tilt_sensor_sample_levels.is_some()
            || self.e_reader_scan_enabled.is_some()
            || self.e_reader_scan_height.is_some()
            || self.advance_e_reader_scanline
            || self.reset_e_reader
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

    fn load_optional_cartridge_save_bytes(
        &self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<Option<Vec<u8>>, DolrusError> {
        self.cartridge_save_file_path
            .as_ref()
            .map_or(Ok(None), |cartridge_save_file_path| {
                Ok(Some(read_program_load_file(
                    console_index,
                    session_step_index,
                    HeadlessGbaProgramLoadFileKind::CartridgeSave,
                    cartridge_save_file_path,
                )?))
            })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HeadlessGbaProgramLoadFileKind {
    Bios,
    CartridgeRom,
    CartridgeSave,
    EReaderScanCard,
    MultibootEwramPayload,
}

impl HeadlessGbaProgramLoadFileKind {
    pub(crate) const fn display_name(self) -> &'static str {
        match self {
            Self::Bios => "BIOS file",
            Self::CartridgeRom => "cartridge ROM file",
            Self::CartridgeSave => "cartridge save file",
            Self::EReaderScanCard => "e-reader scan card file",
            Self::MultibootEwramPayload => "multiboot EWRAM payload file",
        }
    }

    pub(crate) const fn step_flag_name(self) -> &'static str {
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
