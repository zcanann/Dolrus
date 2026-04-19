use std::fs;
use std::path::Path;

use common_errors::DolrusError;

use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport;
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;
use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunOutcome;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionCartridgeSaveWritebackStep {
    console_index: usize,
    session_step_index: usize,
    output_file_path: String,
}

impl HeadlessGbaLinkedSessionCartridgeSaveWritebackStep {
    pub(crate) fn new(
        console_index: usize,
        session_step_index: usize,
        output_file_path: impl Into<String>,
    ) -> Self {
        Self {
            console_index,
            session_step_index,
            output_file_path: output_file_path.into(),
        }
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub fn output_file_path(&self) -> &str {
        &self.output_file_path
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionCartridgeSaveWritebackScript {
    writeback_steps: Vec<HeadlessGbaLinkedSessionCartridgeSaveWritebackStep>,
}

impl HeadlessGbaLinkedSessionCartridgeSaveWritebackScript {
    pub fn with_writeback_step(
        mut self,
        writeback_step: HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
    ) -> Result<Self, DolrusError> {
        if writeback_step.output_file_path().is_empty() {
            return Err(DolrusError::new(format!(
                "app-headless expected a path after --cartridge-save-output-file-step for GBA console {} at session step {}",
                writeback_step.console_index(),
                writeback_step.session_step_index()
            )));
        }

        if self.writeback_steps.iter().any(|existing_step| {
            existing_step.console_index() == writeback_step.console_index() && existing_step.session_step_index() == writeback_step.session_step_index()
        }) {
            return Err(DolrusError::new(format!(
                "app-headless already has a cartridge save output file step for GBA console {} at session step {}",
                writeback_step.console_index(),
                writeback_step.session_step_index()
            )));
        }

        self.writeback_steps.push(writeback_step);
        self.writeback_steps
            .sort_by_key(|writeback_step| (writeback_step.session_step_index(), writeback_step.console_index()));
        Ok(self)
    }

    pub fn has_writeback_steps(&self) -> bool {
        !self.writeback_steps.is_empty()
    }

    pub fn highest_configured_console_index(&self) -> Option<usize> {
        self.writeback_steps
            .iter()
            .map(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::console_index)
            .max()
    }

    pub fn has_writeback_step_for_console(
        &self,
        console_index: usize,
    ) -> bool {
        self.writeback_steps
            .iter()
            .any(|writeback_step| writeback_step.console_index() == console_index)
    }

    pub fn validate_for_machine_count(
        &self,
        machine_count: usize,
    ) -> Result<(), DolrusError> {
        if let Some(first_out_of_range_step) = self
            .writeback_steps
            .iter()
            .find(|writeback_step| writeback_step.console_index() >= machine_count)
        {
            return Err(DolrusError::new(format!(
                "app-headless expected --gba-count to include GBA console {} because a cartridge save output file step was configured for session step {}",
                first_out_of_range_step.console_index(),
                first_out_of_range_step.session_step_index()
            )));
        }

        Ok(())
    }

    pub fn writeback_steps(&self) -> &[HeadlessGbaLinkedSessionCartridgeSaveWritebackStep] {
        &self.writeback_steps
    }

    pub fn validate_against_program_media(
        &self,
        program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
        program_update_files: &HeadlessGbaLinkedSessionProgramUpdateFiles,
    ) -> Result<(), DolrusError> {
        for writeback_step in &self.writeback_steps {
            let program_has_cartridge_rom = program_update_files.has_cartridge_rom_before_session_step(
                writeback_step.console_index(),
                writeback_step.session_step_index(),
                program_load_files.has_cartridge_rom_file_for_console(writeback_step.console_index()),
            );

            if !program_has_cartridge_rom {
                return Err(DolrusError::new(format!(
                    "app-headless expected GBA console {} to already have a cartridge ROM before session step {} when --cartridge-save-output-file-step was configured",
                    writeback_step.console_index(),
                    writeback_step.session_step_index()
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
        for captured_writeback in run_outcome.captured_cartridge_save_writebacks() {
            ensure_parent_directory_exists_for_step_output_file(
                captured_writeback.output_file_path(),
                captured_writeback.console_index(),
                captured_writeback.session_step_index(),
            )?;
            fs::write(captured_writeback.output_file_path(), captured_writeback.save_bytes()).map_err(|error| {
                DolrusError::new(format!(
                    "app-headless could not write the cartridge save output file for GBA console {} at session step {} to '{}': {error}",
                    captured_writeback.console_index(),
                    captured_writeback.session_step_index(),
                    captured_writeback.output_file_path()
                ))
            })?;

            writeback_reports.push(HeadlessGbaLinkedSessionCartridgeSaveWritebackReport::new(
                captured_writeback.console_index(),
                Some(captured_writeback.session_step_index()),
                captured_writeback.machine_media_snapshot().clone(),
                captured_writeback.output_file_path().to_owned(),
                captured_writeback.save_bytes().len(),
            ));
        }

        Ok(writeback_reports)
    }
}

fn ensure_parent_directory_exists_for_step_output_file(
    output_file_path: &str,
    console_index: usize,
    session_step_index: usize,
) -> Result<(), DolrusError> {
    let Some(parent_directory) = Path::new(output_file_path).parent() else {
        return Ok(());
    };
    if parent_directory.as_os_str().is_empty() {
        return Ok(());
    }

    fs::create_dir_all(parent_directory).map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not create the parent directory '{}' for the cartridge save output file for GBA console {console_index} at session step {session_step_index}: {error}",
            parent_directory.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use emulation_session_types::SessionId;

    use crate::headless_gba_linked_session_cartridge_save_writeback_capture::HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback;
    use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionRunReport;
    use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineMediaSnapshot;
    use crate::headless_gba_linked_session_owner_step_results::HeadlessGbaLinkedSessionOwnerStepResults;
    use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
    use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
    use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;
    use crate::headless_gba_linked_session_run_outcome::{HeadlessGbaLinkedSessionRunOutcome, HeadlessGbaLinkedSessionRunTermination};

    use super::{HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep};

    #[test]
    fn with_writeback_step_orders_steps_by_session_step_then_console() {
        let writeback_script = HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
            .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(1, 2, "C:/captures/console-1.sav"))
            .unwrap()
            .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 1, "C:/captures/console-0.sav"))
            .unwrap()
            .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(
                0,
                2,
                "C:/captures/console-0-step-2.sav",
            ))
            .unwrap();

        assert_eq!(
            writeback_script.writeback_steps(),
            &[
                HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 1, "C:/captures/console-0.sav"),
                HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 2, "C:/captures/console-0-step-2.sav"),
                HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(1, 2, "C:/captures/console-1.sav"),
            ]
        );
        assert_eq!(writeback_script.highest_configured_console_index(), Some(1));
    }

    #[test]
    fn with_writeback_step_rejects_duplicate_console_and_step_pairs() {
        let error = HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
            .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 1, "C:/captures/first.sav"))
            .unwrap()
            .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 1, "C:/captures/second.sav"))
            .unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless already has a cartridge save output file step for GBA console 0 at session step 1"
        );
    }

    #[test]
    fn validate_against_program_media_accepts_step_writebacks_before_same_step_replacements() {
        let writeback_script = HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
            .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 1, "C:/captures/before-replace.sav"))
            .unwrap();
        let program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_cartridge_rom_file_path(0, "C:/roms/game.gba")
            .unwrap();
        let program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_clear_program_step(0, 1)
            .unwrap();

        writeback_script
            .validate_against_program_media(&program_load_files, &program_update_files)
            .unwrap();
    }

    #[test]
    fn validate_against_program_media_rejects_step_writebacks_without_an_earlier_cartridge() {
        let writeback_script = HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
            .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 0, "C:/captures/before-load.sav"))
            .unwrap();
        let program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_cartridge_rom_file_path_step(0, 0, "C:/roms/game.gba")
            .unwrap();

        let validation_error = writeback_script
            .validate_against_program_media(&HeadlessGbaLinkedSessionProgramLoadFiles::default(), &program_update_files)
            .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "app-headless expected GBA console 0 to already have a cartridge ROM before session step 0 when --cartridge-save-output-file-step was configured"
        );
    }

    #[test]
    fn validate_against_program_media_rejects_step_writebacks_after_earlier_program_clears() {
        let writeback_script = HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
            .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 2, "C:/captures/after-clear.sav"))
            .unwrap();
        let program_load_files = HeadlessGbaLinkedSessionProgramLoadFiles::default()
            .with_cartridge_rom_file_path(0, "C:/roms/game.gba")
            .unwrap();
        let program_update_files = HeadlessGbaLinkedSessionProgramUpdateFiles::default()
            .with_clear_program_step(0, 1)
            .unwrap();

        let validation_error = writeback_script
            .validate_against_program_media(&program_load_files, &program_update_files)
            .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "app-headless expected GBA console 0 to already have a cartridge ROM before session step 2 when --cartridge-save-output-file-step was configured"
        );
    }

    #[test]
    fn write_reports_from_run_outcome_creates_missing_parent_directories_for_step_output_paths() {
        let temporary_directory = create_temporary_media_directory("writeback-step-missing-parent");
        let cartridge_save_output_file_path = temporary_directory
            .join("nested")
            .join("exports")
            .join("step-output.sav");
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            None,
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:/roms/test.gba".to_owned()),
        );
        let mut owner_step_results = HeadlessGbaLinkedSessionOwnerStepResults::default();
        owner_step_results.push_cartridge_save_writeback(HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback::new(
            0,
            1,
            machine_media_snapshot.clone(),
            cartridge_save_output_file_path.display().to_string(),
            vec![0xCD; 24],
        ));
        let run_outcome = HeadlessGbaLinkedSessionRunOutcome::new(
            SessionId(124),
            1,
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default()],
            vec![machine_media_snapshot],
            vec![None],
            owner_step_results,
            HeadlessGbaLinkedSessionRunReport::default(),
            HeadlessGbaLinkedSessionRunTermination::CompletedFrameTargetReached,
        );

        assert!(!cartridge_save_output_file_path.parent().unwrap().exists());

        let writeback_reports = HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
            .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(
                0,
                1,
                cartridge_save_output_file_path.display().to_string(),
            ))
            .unwrap()
            .write_reports_from_run_outcome(&run_outcome)
            .unwrap();

        assert_eq!(writeback_reports.len(), 1);
        assert_eq!(writeback_reports[0].session_step_index(), Some(1));
        assert_eq!(writeback_reports[0].output_file_path(), cartridge_save_output_file_path.display().to_string());
        assert_eq!(writeback_reports[0].written_byte_count(), 24);
        assert_eq!(fs::read(&cartridge_save_output_file_path).unwrap(), vec![0xCD; 24]);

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
