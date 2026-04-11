use std::borrow::ToOwned;
use std::fs;
use std::path::Path;

use common_errors::DolrusError;
use emulation_gba_loader::GbaProgramLoadReport;

use crate::headless_gba_linked_session_machine_media_snapshot::{
    HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot, HeadlessGbaLinkedSessionMachineMediaSnapshot,
};
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;
use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunOutcome;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionCartridgeSaveWritebackReport {
    console_index: usize,
    session_step_index: Option<usize>,
    machine_media_snapshot: HeadlessGbaLinkedSessionMachineMediaSnapshot,
    output_file_path: String,
    written_byte_count: usize,
}

impl HeadlessGbaLinkedSessionCartridgeSaveWritebackReport {
    pub(crate) fn new(
        console_index: usize,
        session_step_index: Option<usize>,
        machine_media_snapshot: HeadlessGbaLinkedSessionMachineMediaSnapshot,
        output_file_path: String,
        written_byte_count: usize,
    ) -> Self {
        Self {
            console_index,
            session_step_index,
            machine_media_snapshot,
            output_file_path,
            written_byte_count,
        }
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn session_step_index(&self) -> Option<usize> {
        self.session_step_index
    }

    pub fn output_file_path(&self) -> &str {
        &self.output_file_path
    }

    pub const fn written_byte_count(&self) -> usize {
        self.written_byte_count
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
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles {
    machine_cartridge_save_output_file_paths: Vec<Option<String>>,
}

impl HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles {
    pub fn with_cartridge_save_output_file_path(
        mut self,
        console_index: usize,
        cartridge_save_output_file_path: impl Into<String>,
    ) -> Result<Self, DolrusError> {
        let cartridge_save_output_file_path = cartridge_save_output_file_path.into();
        if cartridge_save_output_file_path.is_empty() {
            return Err(DolrusError::new(format!(
                "app-headless expected a path after --cartridge-save-output-file for GBA console {console_index}"
            )));
        }

        self.ensure_machine_output_file_paths(console_index);
        let target_output_file_path = &mut self.machine_cartridge_save_output_file_paths[console_index];
        if target_output_file_path.is_some() {
            return Err(DolrusError::new(format!(
                "app-headless received multiple cartridge save output file entries for GBA console {console_index}"
            )));
        }

        *target_output_file_path = Some(cartridge_save_output_file_path);
        Ok(self)
    }

    pub fn has_writeback_file_paths(&self) -> bool {
        self.machine_cartridge_save_output_file_paths
            .iter()
            .any(Option::is_some)
    }

    pub fn highest_configured_console_index(&self) -> Option<usize> {
        self.machine_cartridge_save_output_file_paths
            .iter()
            .rposition(Option::is_some)
    }

    pub fn output_file_path_for_console(
        &self,
        console_index: usize,
    ) -> Option<&str> {
        self.machine_cartridge_save_output_file_paths
            .get(console_index)
            .and_then(Option::as_deref)
    }

    pub fn validate_for_machine_count(
        &self,
        machine_count: usize,
    ) -> Result<(), DolrusError> {
        if !self.has_writeback_file_paths() {
            return Ok(());
        }

        if let Some(first_out_of_range_console_index) = self
            .machine_cartridge_save_output_file_paths
            .iter()
            .enumerate()
            .skip(machine_count)
            .find_map(|(console_index, output_file_path)| output_file_path.as_ref().map(|_| console_index))
        {
            return Err(DolrusError::new(format!(
                "app-headless expected --gba-count to include GBA console {first_out_of_range_console_index} because cartridge save output files were configured for it"
            )));
        }

        Ok(())
    }

    pub fn validate_against_program_media(
        &self,
        program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
        program_update_files: &HeadlessGbaLinkedSessionProgramUpdateFiles,
    ) -> Result<(), DolrusError> {
        for (console_index, output_file_path) in self.machine_cartridge_save_output_file_paths.iter().enumerate() {
            if output_file_path.is_none() {
                continue;
            }

            let final_program_has_cartridge_rom = program_update_files
                .final_program_has_cartridge_rom_file_for_console(console_index)
                .unwrap_or_else(|| program_load_files.has_cartridge_rom_file_for_console(console_index));

            if !final_program_has_cartridge_rom {
                return Err(DolrusError::new(format!(
                    "app-headless expected the final configured program for GBA console {console_index} to include a cartridge ROM when a cartridge save output file was configured"
                )));
            }
        }

        Ok(())
    }

    pub fn write_reports_from_run_outcome(
        &self,
        run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
    ) -> Result<Vec<HeadlessGbaLinkedSessionCartridgeSaveWritebackReport>, DolrusError> {
        self.validate_for_machine_count(run_outcome.attached_console_count())?;

        let mut writeback_reports = Vec::new();
        for (console_index, output_file_path) in self.machine_cartridge_save_output_file_paths.iter().enumerate() {
            let Some(output_file_path) = output_file_path.as_ref() else {
                continue;
            };
            let Some(cartridge_save_bytes) = run_outcome.cartridge_save_bytes(console_index) else {
                return Err(DolrusError::new(format!(
                    "app-headless expected cartridge save bytes for GBA console {console_index} when --cartridge-save-output-file was configured"
                )));
            };
            let final_machine_media_snapshot = run_outcome
                .final_machine_media_snapshot(console_index)
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "app-headless expected final machine media for GBA console {console_index} when --cartridge-save-output-file was configured"
                    ))
                })?;
            final_machine_media_snapshot
                .machine_media_provenance()
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "app-headless expected final media provenance for GBA console {console_index} when --cartridge-save-output-file was configured"
                    ))
                })?;
            let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
                final_machine_media_snapshot.machine_load_report().cloned(),
                final_machine_media_snapshot.machine_media_provenance(),
                final_machine_media_snapshot
                    .cartridge_rom_source_path()
                    .map(ToOwned::to_owned),
            )
            .with_display_state(final_machine_media_snapshot.machine_display_state())
            .with_runtime_state(final_machine_media_snapshot.machine_runtime_state())
            .with_recent_hle_software_interrupt_state(
                final_machine_media_snapshot
                    .machine_recent_hle_software_interrupt_state()
                    .cloned(),
            )
            .with_cartridge_hardware_snapshot(final_machine_media_snapshot.machine_cartridge_hardware_snapshot());

            ensure_parent_directory_exists_for_output_file(output_file_path, console_index)?;
            fs::write(output_file_path, cartridge_save_bytes).map_err(|error| {
                DolrusError::new(format!(
                    "app-headless could not write the cartridge save output file for GBA console {console_index} to '{}': {error}",
                    output_file_path
                ))
            })?;
            writeback_reports.push(HeadlessGbaLinkedSessionCartridgeSaveWritebackReport::new(
                console_index,
                None,
                machine_media_snapshot,
                output_file_path.clone(),
                cartridge_save_bytes.len(),
            ));
        }

        Ok(writeback_reports)
    }

    fn ensure_machine_output_file_paths(
        &mut self,
        console_index: usize,
    ) {
        while self.machine_cartridge_save_output_file_paths.len() <= console_index {
            self.machine_cartridge_save_output_file_paths.push(None);
        }
    }
}

fn ensure_parent_directory_exists_for_output_file(
    output_file_path: &str,
    console_index: usize,
) -> Result<(), DolrusError> {
    let Some(parent_directory) = Path::new(output_file_path).parent() else {
        return Ok(());
    };
    if parent_directory.as_os_str().is_empty() {
        return Ok(());
    }

    fs::create_dir_all(parent_directory).map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not create the parent directory '{}' for the cartridge save output file for GBA console {console_index}: {error}",
            parent_directory.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use emulation_gba_loader::GbaProgramLoadRequest;
    use emulation_session_types::SessionId;

    use super::{HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles, HeadlessGbaLinkedSessionCartridgeSaveWritebackReport};
    use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
    use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionRunReport;
    use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineMediaSnapshot;
    use crate::headless_gba_linked_session_owner_step_results::HeadlessGbaLinkedSessionOwnerStepResults;
    use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
    use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
    use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;
    use crate::headless_gba_linked_session_run_outcome::{HeadlessGbaLinkedSessionRunOutcome, HeadlessGbaLinkedSessionRunTermination};
    use crate::headless_gba_linked_session_runner::{
        HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_program_load_requests, run_gba_linked_session_with_driver,
    };
    use crate::headless_gba_test_media::build_test_cartridge_rom;

    #[test]
    fn validate_against_program_media_rejects_output_paths_without_matching_final_cartridge_rom_files() {
        let writeback_files = HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
            .with_cartridge_save_output_file_path(0, "C:/roms/test.sav")
            .unwrap();

        let validation_error = writeback_files
            .validate_against_program_media(
                &HeadlessGbaLinkedSessionProgramLoadFiles::default(),
                &HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
            )
            .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "app-headless expected the final configured program for GBA console 0 to include a cartridge ROM when a cartridge save output file was configured"
        );
    }

    #[test]
    fn validate_against_program_media_accepts_output_paths_for_step_loaded_cartridges() {
        let writeback_files = HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
            .with_cartridge_save_output_file_path(0, "C:/roms/test.sav")
            .unwrap();
        let program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_cartridge_rom_file_path_step(0, 1, "C:/roms/test.gba")
            .unwrap();

        writeback_files
            .validate_against_program_media(&HeadlessGbaLinkedSessionProgramLoadFiles::default(), &program_update_files)
            .unwrap();
    }

    #[test]
    fn write_from_run_outcome_persists_exported_cartridge_save_bytes() {
        std::thread::Builder::new()
            .name("app-headless-save-writeback-files-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("writeback-files");
                let cartridge_rom_file_path = temporary_directory.join("test.gba");
                let cartridge_save_output_file_path = temporary_directory.join("test-output.sav");

                let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
                fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();

                let run_outcome = run_gba_linked_session_program_load_requests(
                    HeadlessGbaLinkedSessionRunConfiguration::default()
                        .with_session_id(SessionId(120))
                        .with_target_completed_frame_publication_count(0),
                    HeadlessGbaLinkedSessionProgramLoadFiles::default()
                        .with_cartridge_rom_file_path(0, cartridge_rom_file_path.display().to_string())
                        .unwrap()
                        .load_program_request_slots(1)
                        .unwrap(),
                )
                .unwrap();

                let writeback_reports = HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
                    .with_cartridge_save_output_file_path(0, cartridge_save_output_file_path.display().to_string())
                    .unwrap()
                    .write_reports_from_run_outcome(&run_outcome)
                    .unwrap();

                assert_eq!(
                    writeback_reports,
                    vec![HeadlessGbaLinkedSessionCartridgeSaveWritebackReport::new(
                        0,
                        None,
                        HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
                            Some(
                                run_outcome.final_machine_media_views()[0]
                                    .machine_load_report()
                                    .unwrap()
                                    .clone()
                            ),
                            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
                            Some(cartridge_rom_file_path.display().to_string()),
                        )
                        .with_display_state(run_outcome.final_machine_media_views()[0].machine_display_state())
                        .with_runtime_state(run_outcome.final_machine_media_views()[0].machine_runtime_state()),
                        cartridge_save_output_file_path.display().to_string(),
                        0x0000_8000,
                    )]
                );
                assert_eq!(fs::read(&cartridge_save_output_file_path).unwrap(), vec![0xFF; 0x0000_8000]);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn write_from_run_outcome_appends_rtc_trailer_for_rtc_backed_cartridges() {
        std::thread::Builder::new()
            .name("app-headless-save-writeback-files-rtc-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("writeback-files-rtc");
                let cartridge_rom_file_path = temporary_directory.join("rtc-test.gba");
                let cartridge_save_output_file_path = temporary_directory.join("rtc-test-output.sav");

                let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                cartridge_rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");
                cartridge_rom_bytes[0x0120..0x0128].copy_from_slice(b"SIIRTC_V");
                fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();

                let run_outcome = run_gba_linked_session_program_load_requests(
                    HeadlessGbaLinkedSessionRunConfiguration::default()
                        .with_session_id(SessionId(122))
                        .with_target_completed_frame_publication_count(0),
                    HeadlessGbaLinkedSessionProgramLoadFiles::default()
                        .with_cartridge_rom_file_path(0, cartridge_rom_file_path.display().to_string())
                        .unwrap()
                        .load_program_request_slots(1)
                        .unwrap(),
                )
                .unwrap();

                let writeback_reports = HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
                    .with_cartridge_save_output_file_path(0, cartridge_save_output_file_path.display().to_string())
                    .unwrap()
                    .write_reports_from_run_outcome(&run_outcome)
                    .unwrap();
                let written_save_bytes = fs::read(&cartridge_save_output_file_path).unwrap();

                assert_eq!(writeback_reports.len(), 1);
                assert_eq!(writeback_reports[0].written_byte_count(), 0x0002_0010);
                assert_eq!(written_save_bytes.len(), 0x0002_0010);
                assert_eq!(&written_save_bytes[0x0002_0000..0x0002_0007], &[0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x00]);
                assert_eq!(written_save_bytes[0x0002_0007], 0x40);
                assert_eq!(&written_save_bytes[0x0002_0008..0x0002_0010], &0u64.to_le_bytes());
                assert!(
                    writeback_reports[0]
                        .machine_cartridge_hardware_snapshot()
                        .unwrap()
                        .provisioned_rtc_gpio()
                );

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn write_from_run_outcome_marks_direct_driver_media_as_driver_provided() {
        std::thread::Builder::new()
            .name("app-headless-save-writeback-driver-provenance-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("writeback-driver-provenance");
                let cartridge_rom_file_path = temporary_directory.join("test.gba");
                let cartridge_save_output_file_path = temporary_directory.join("test-output.sav");

                let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
                fs::write(&cartridge_rom_file_path, &cartridge_rom_bytes).unwrap();

                let program_load_request = GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes);
                let linked_session_driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(SessionId(121), &[program_load_request]).unwrap();
                let run_outcome = run_gba_linked_session_with_driver(
                    HeadlessGbaLinkedSessionRunConfiguration::default()
                        .with_session_id(SessionId(121))
                        .with_target_completed_frame_publication_count(0),
                    linked_session_driver,
                )
                .unwrap();

                let writeback_reports = HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
                    .with_cartridge_save_output_file_path(0, cartridge_save_output_file_path.display().to_string())
                    .unwrap()
                    .write_reports_from_run_outcome(&run_outcome)
                    .unwrap();

                assert_eq!(
                    writeback_reports,
                    vec![HeadlessGbaLinkedSessionCartridgeSaveWritebackReport::new(
                        0,
                        None,
                        HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
                            Some(
                                run_outcome.final_machine_media_views()[0]
                                    .machine_load_report()
                                    .unwrap()
                                    .clone()
                            ),
                            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::DriverProvided),
                            None,
                        )
                        .with_display_state(run_outcome.final_machine_media_views()[0].machine_display_state())
                        .with_runtime_state(run_outcome.final_machine_media_views()[0].machine_runtime_state()),
                        cartridge_save_output_file_path.display().to_string(),
                        0x0000_8000,
                    )]
                );
                assert_eq!(fs::read(&cartridge_save_output_file_path).unwrap(), vec![0xFF; 0x0000_8000]);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn write_from_run_outcome_creates_missing_parent_directories_for_output_paths() {
        let temporary_directory = create_temporary_media_directory("writeback-files-missing-parent");
        let cartridge_save_output_file_path = temporary_directory
            .join("nested")
            .join("exports")
            .join("test-output.sav");
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            None,
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:/roms/test.gba".to_owned()),
        );
        let run_outcome = HeadlessGbaLinkedSessionRunOutcome::new(
            SessionId(123),
            1,
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default()],
            vec![machine_media_snapshot.clone()],
            vec![Some(vec![0xAB; 16])],
            HeadlessGbaLinkedSessionOwnerStepResults::default(),
            HeadlessGbaLinkedSessionRunReport::default(),
            HeadlessGbaLinkedSessionRunTermination::CompletedFrameTargetReached,
        );

        assert!(!cartridge_save_output_file_path.parent().unwrap().exists());

        let writeback_reports = HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
            .with_cartridge_save_output_file_path(0, cartridge_save_output_file_path.display().to_string())
            .unwrap()
            .write_reports_from_run_outcome(&run_outcome)
            .unwrap();

        assert_eq!(writeback_reports.len(), 1);
        assert_eq!(writeback_reports[0].output_file_path(), cartridge_save_output_file_path.display().to_string());
        assert_eq!(writeback_reports[0].written_byte_count(), 16);
        assert_eq!(fs::read(&cartridge_save_output_file_path).unwrap(), vec![0xAB; 16]);

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    fn create_temporary_media_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!("dolrus-app-headless-save-writeback-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }
        fs::create_dir_all(&temporary_directory).unwrap();

        temporary_directory
    }
}
