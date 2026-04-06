use std::collections::BTreeMap;

use common_errors::DolrusError;

use crate::headless_gba_linked_session_machine_program_update_files::{HeadlessGbaMachineProgramUpdateFiles, HeadlessGbaProgramLoadFileKind};
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateScript;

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
        step_files.push_e_reader_scan_card_file_path(console_index, session_step_index, e_reader_scan_card_file_path)?;
        Ok(self)
    }

    pub fn with_light_sensor_luminance_level_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
        light_sensor_luminance_level: u8,
    ) -> Result<Self, DolrusError> {
        let step_files = self
            .step_file_updates
            .entry((session_step_index, console_index))
            .or_default();
        step_files.set_light_sensor_luminance_level(console_index, session_step_index, light_sensor_luminance_level)?;
        Ok(self)
    }

    pub fn with_gyro_sensor_sample_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
        gyro_sensor_sample: u16,
    ) -> Result<Self, DolrusError> {
        let step_files = self
            .step_file_updates
            .entry((session_step_index, console_index))
            .or_default();
        step_files.set_gyro_sensor_sample(console_index, session_step_index, gyro_sensor_sample)?;
        Ok(self)
    }

    pub fn with_tilt_sensor_sample_levels_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
        x_sample: u16,
        y_sample: u16,
    ) -> Result<Self, DolrusError> {
        let step_files = self
            .step_file_updates
            .entry((session_step_index, console_index))
            .or_default();
        step_files.set_tilt_sensor_sample_levels(console_index, session_step_index, x_sample, y_sample)?;
        Ok(self)
    }

    pub fn with_e_reader_scan_enabled_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
        scan_enabled: bool,
    ) -> Result<Self, DolrusError> {
        let step_files = self
            .step_file_updates
            .entry((session_step_index, console_index))
            .or_default();
        step_files.set_e_reader_scan_enabled(console_index, session_step_index, scan_enabled)?;
        Ok(self)
    }

    pub fn with_e_reader_scan_height_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
        scan_height: u16,
    ) -> Result<Self, DolrusError> {
        let step_files = self
            .step_file_updates
            .entry((session_step_index, console_index))
            .or_default();
        step_files.set_e_reader_scan_height(console_index, session_step_index, scan_height)?;
        Ok(self)
    }

    pub fn with_e_reader_scan_advance_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<Self, DolrusError> {
        let step_files = self
            .step_file_updates
            .entry((session_step_index, console_index))
            .or_default();
        step_files.set_advance_e_reader_scanline(console_index, session_step_index)?;
        Ok(self)
    }

    pub fn with_e_reader_reset_step(
        mut self,
        console_index: usize,
        session_step_index: usize,
    ) -> Result<Self, DolrusError> {
        let step_files = self
            .step_file_updates
            .entry((session_step_index, console_index))
            .or_default();
        step_files.set_reset_e_reader(console_index, session_step_index)?;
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

    pub fn final_cartridge_rom_file_path_for_console(
        &self,
        console_index: usize,
        program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    ) -> Option<String> {
        let mut final_cartridge_rom_file_path = program_load_files
            .cartridge_rom_file_path_for_console(console_index)
            .map(str::to_owned);

        for ((_, configured_console_index), machine_program_update_files) in &self.step_file_updates {
            if *configured_console_index != console_index {
                continue;
            }

            final_cartridge_rom_file_path = machine_program_update_files.effective_cartridge_rom_file_path_after_update(final_cartridge_rom_file_path);
        }

        final_cartridge_rom_file_path
    }

    pub fn cartridge_rom_file_path_for_console_at_session_step(
        &self,
        console_index: usize,
        session_step_index: usize,
        program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    ) -> Option<String> {
        let mut cartridge_rom_file_path = program_load_files
            .cartridge_rom_file_path_for_console(console_index)
            .map(str::to_owned);

        for ((configured_session_step_index, configured_console_index), machine_program_update_files) in &self.step_file_updates {
            if *configured_console_index != console_index {
                continue;
            }
            if *configured_session_step_index > session_step_index {
                break;
            }

            cartridge_rom_file_path = machine_program_update_files.effective_cartridge_rom_file_path_after_update(cartridge_rom_file_path);
        }

        cartridge_rom_file_path
    }

    pub fn cartridge_rom_file_path_for_console_before_session_step(
        &self,
        console_index: usize,
        session_step_index: usize,
        program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    ) -> Option<String> {
        let mut cartridge_rom_file_path = program_load_files
            .cartridge_rom_file_path_for_console(console_index)
            .map(str::to_owned);

        for ((configured_session_step_index, configured_console_index), machine_program_update_files) in &self.step_file_updates {
            if *configured_session_step_index >= session_step_index {
                break;
            }
            if *configured_console_index != console_index {
                continue;
            }

            cartridge_rom_file_path = machine_program_update_files.effective_cartridge_rom_file_path_after_update(cartridge_rom_file_path);
        }

        cartridge_rom_file_path
    }

    pub fn has_cartridge_rom_before_session_step(
        &self,
        console_index: usize,
        session_step_index: usize,
        initial_program_has_cartridge_rom: bool,
    ) -> bool {
        let mut program_has_cartridge_rom = initial_program_has_cartridge_rom;
        for ((configured_session_step_index, configured_console_index), machine_program_update_files) in &self.step_file_updates {
            if *configured_session_step_index >= session_step_index {
                break;
            }
            if *configured_console_index != console_index {
                continue;
            }

            program_has_cartridge_rom = machine_program_update_files.effective_cartridge_rom_presence_after_update(program_has_cartridge_rom);
        }

        program_has_cartridge_rom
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
                    return Err(DolrusError::new(
                        machine_program_update_files.missing_existing_cartridge_rom_error_message(console_index, *session_step_index),
                    ));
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
    fn load_program_update_script_rejects_save_files_without_matching_rom_files_for_same_step_program_reloads() {
        let temporary_directory = create_temporary_media_directory("program-update-save-without-rom");
        let cartridge_save_file_path = temporary_directory.join("test.sav");
        let multiboot_payload_file_path = temporary_directory.join("test.mb");

        fs::write(&cartridge_save_file_path, [0xA5; 32]).unwrap();
        fs::write(&multiboot_payload_file_path, [0x01, 0x02, 0x03, 0x04]).unwrap();

        let error = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_multiboot_ewram_payload_file_path_step(0, 1, multiboot_payload_file_path.display().to_string())
            .unwrap()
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
    fn final_cartridge_rom_file_path_for_console_tracks_initial_and_step_replaced_rom_paths() {
        let initial_program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_cartridge_rom_file_path(0, "C:/roms/initial.gba")
            .unwrap();
        let program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_cartridge_rom_file_path_step(0, 1, "C:/roms/replaced.gba")
            .unwrap()
            .with_clear_program_step(0, 2)
            .unwrap()
            .with_cartridge_rom_file_path_step(0, 3, "C:/roms/final.gba")
            .unwrap();

        assert_eq!(
            program_update_files.final_cartridge_rom_file_path_for_console(0, &initial_program_load_files),
            Some("C:/roms/final.gba".to_owned())
        );
    }

    #[test]
    fn cartridge_rom_file_path_for_console_at_session_step_uses_same_step_replacements() {
        let initial_program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_cartridge_rom_file_path(0, "C:/roms/initial.gba")
            .unwrap();
        let program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_cartridge_rom_file_path_step(0, 1, "C:/roms/replaced.gba")
            .unwrap()
            .with_clear_program_step(0, 2)
            .unwrap()
            .with_cartridge_rom_file_path_step(0, 3, "C:/roms/final.gba")
            .unwrap();

        assert_eq!(
            program_update_files.cartridge_rom_file_path_for_console_at_session_step(0, 0, &initial_program_load_files),
            Some("C:/roms/initial.gba".to_owned())
        );
        assert_eq!(
            program_update_files.cartridge_rom_file_path_for_console_at_session_step(0, 1, &initial_program_load_files),
            Some("C:/roms/replaced.gba".to_owned())
        );
        assert_eq!(
            program_update_files.cartridge_rom_file_path_for_console_at_session_step(0, 2, &initial_program_load_files),
            None
        );
        assert_eq!(
            program_update_files.cartridge_rom_file_path_for_console_at_session_step(0, 3, &initial_program_load_files),
            Some("C:/roms/final.gba".to_owned())
        );
    }

    #[test]
    fn cartridge_rom_file_path_for_console_before_session_step_ignores_same_step_replacements() {
        let initial_program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_cartridge_rom_file_path(0, "C:/roms/initial.gba")
            .unwrap();
        let program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_clear_program_step(0, 1)
            .unwrap()
            .with_cartridge_rom_file_path_step(0, 2, "C:/roms/reloaded.gba")
            .unwrap()
            .with_cartridge_rom_file_path_step(0, 3, "C:/roms/final.gba")
            .unwrap();

        assert_eq!(
            program_update_files.cartridge_rom_file_path_for_console_before_session_step(0, 0, &initial_program_load_files),
            Some("C:/roms/initial.gba".to_owned())
        );
        assert_eq!(
            program_update_files.cartridge_rom_file_path_for_console_before_session_step(0, 1, &initial_program_load_files),
            Some("C:/roms/initial.gba".to_owned())
        );
        assert_eq!(
            program_update_files.cartridge_rom_file_path_for_console_before_session_step(0, 2, &initial_program_load_files),
            None
        );
        assert_eq!(
            program_update_files.cartridge_rom_file_path_for_console_before_session_step(0, 3, &initial_program_load_files),
            Some("C:/roms/reloaded.gba".to_owned())
        );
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
            crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateStep::UpdateCartridgeState(_)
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
            crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateStep::UpdateCartridgeState(
                program_update_cartridge_state_step,
            ) => {
                assert_eq!(program_update_cartridge_state_step.console_index(), 0);
                assert_eq!(program_update_cartridge_state_step.session_step_index(), 1);
                assert_eq!(program_update_cartridge_state_step.cartridge_save_bytes(), None);
                assert_eq!(program_update_cartridge_state_step.queued_e_reader_scan_card_bytes(), &[vec![0x12, 0x34]]);
            }
            other_step => panic!("expected an existing-cartridge update step, received {other_step:?}"),
        }

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn load_program_update_script_builds_existing_cartridge_update_steps_for_save_files_without_same_step_rom_files() {
        let temporary_directory = create_temporary_media_directory("program-update-save-without-rom");
        let cartridge_save_file_path = temporary_directory.join("game.sav");

        fs::write(&cartridge_save_file_path, [0xA5; 32]).unwrap();

        let program_update_script = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_cartridge_save_file_path_step(0, 1, cartridge_save_file_path.display().to_string())
            .unwrap()
            .load_program_update_script(1)
            .unwrap();

        assert_eq!(program_update_script.program_update_steps().len(), 1);
        match &program_update_script.program_update_steps()[0] {
            crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateStep::UpdateCartridgeState(
                program_update_cartridge_state_step,
            ) => {
                assert_eq!(program_update_cartridge_state_step.console_index(), 0);
                assert_eq!(program_update_cartridge_state_step.session_step_index(), 1);
                assert_eq!(program_update_cartridge_state_step.cartridge_save_bytes(), Some(&[0xA5; 32][..]));
                assert!(
                    program_update_cartridge_state_step
                        .queued_e_reader_scan_card_bytes()
                        .is_empty()
                );
            }
            other_step => panic!("expected an existing-cartridge update step, received {other_step:?}"),
        }

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn load_program_update_script_builds_existing_cartridge_update_steps_for_sensor_and_e_reader_flags() {
        let program_update_script = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_light_sensor_luminance_level_step(0, 1, 3)
            .unwrap()
            .with_gyro_sensor_sample_step(0, 1, 0x0ABC)
            .unwrap()
            .with_tilt_sensor_sample_levels_step(0, 1, 0x0345, 0x0678)
            .unwrap()
            .with_e_reader_scan_enabled_step(0, 1, true)
            .unwrap()
            .with_e_reader_scan_height_step(0, 1, 14)
            .unwrap()
            .with_e_reader_scan_advance_step(0, 1)
            .unwrap()
            .with_e_reader_reset_step(0, 1)
            .unwrap()
            .load_program_update_script(1)
            .unwrap();

        assert_eq!(program_update_script.program_update_steps().len(), 1);
        match &program_update_script.program_update_steps()[0] {
            crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateStep::UpdateCartridgeState(
                program_update_cartridge_state_step,
            ) => {
                assert_eq!(program_update_cartridge_state_step.console_index(), 0);
                assert_eq!(program_update_cartridge_state_step.session_step_index(), 1);
                assert_eq!(program_update_cartridge_state_step.light_sensor_luminance_level(), Some(3));
                assert_eq!(program_update_cartridge_state_step.gyro_sensor_sample(), Some(0x0ABC));
                assert_eq!(program_update_cartridge_state_step.tilt_sensor_sample_levels(), Some((0x0345, 0x0678)));
                assert_eq!(program_update_cartridge_state_step.e_reader_scan_enabled(), Some(true));
                assert_eq!(program_update_cartridge_state_step.e_reader_scan_height(), Some(14));
                assert!(program_update_cartridge_state_step.advances_e_reader_scanline());
                assert!(program_update_cartridge_state_step.resets_e_reader());
            }
            other_step => panic!("expected an existing-cartridge update step, received {other_step:?}"),
        }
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

    #[test]
    fn validate_against_program_media_rejects_sensor_steps_without_loaded_cartridges() {
        let validation_error = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_light_sensor_luminance_level_step(0, 1, 3)
            .unwrap()
            .validate_against_program_media(&HeadlessGbaLinkedSessionProgramLoadFiles::default())
            .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "app-headless expected GBA console 0 to already have a cartridge ROM before session step 1 when a cartridge hardware update was configured without a same-step cartridge ROM replacement"
        );
    }

    #[test]
    fn load_program_update_script_rejects_same_step_program_load_files_combined_with_sensor_flags() {
        let temporary_directory = create_temporary_media_directory("program-update-sensor-load-conflict");
        let cartridge_rom_file_path = temporary_directory.join("game.gba");

        fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let load_error = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_cartridge_rom_file_path_step(0, 1, cartridge_rom_file_path.display().to_string())
            .unwrap()
            .with_light_sensor_luminance_level_step(0, 1, 3)
            .unwrap()
            .load_program_update_script(1)
            .unwrap_err();

        assert_eq!(
            load_error.message(),
            "app-headless cannot combine cartridge hardware update flags with same-step program load files for GBA console 0 at session step 1"
        );

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn validate_against_program_media_accepts_save_only_steps_after_initial_cartridge_loads() {
        let program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_cartridge_rom_file_path(0, "C:/roms/game.gba")
            .unwrap();
        let program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_cartridge_save_file_path_step(0, 1, "C:/roms/game.sav")
            .unwrap();

        program_update_files
            .validate_against_program_media(&program_load_files)
            .unwrap();
    }

    #[test]
    fn validate_against_program_media_rejects_save_only_steps_without_loaded_cartridges() {
        let validation_error = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_cartridge_save_file_path_step(0, 1, "C:/roms/game.sav")
            .unwrap()
            .validate_against_program_media(&HeadlessGbaLinkedSessionProgramLoadFiles::default())
            .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "app-headless expected GBA console 0 to already have a cartridge ROM before session step 1 when a cartridge save file was configured without a same-step cartridge ROM replacement"
        );
    }

    #[test]
    fn has_cartridge_rom_before_session_step_ignores_same_step_replacements() {
        let program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_clear_program_step(0, 1)
            .unwrap()
            .with_cartridge_rom_file_path_step(0, 2, "C:/roms/reload.gba")
            .unwrap();

        assert!(program_update_files.has_cartridge_rom_before_session_step(0, 1, true));
        assert!(!program_update_files.has_cartridge_rom_before_session_step(0, 2, true));
        assert!(program_update_files.has_cartridge_rom_before_session_step(0, 3, true));
    }

    #[test]
    fn has_cartridge_rom_before_session_step_applies_only_earlier_updates() {
        let program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_cartridge_rom_file_path_step(0, 0, "C:/roms/first.gba")
            .unwrap()
            .with_multiboot_ewram_payload_file_path_step(0, 2, "C:/roms/replacement.mb")
            .unwrap();

        assert!(!program_update_files.has_cartridge_rom_before_session_step(0, 0, false));
        assert!(program_update_files.has_cartridge_rom_before_session_step(0, 1, false));
        assert!(program_update_files.has_cartridge_rom_before_session_step(0, 2, false));
        assert!(!program_update_files.has_cartridge_rom_before_session_step(0, 3, false));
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
