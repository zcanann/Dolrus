use std::fs;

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
                captured_writeback.machine_media_provenance(),
                captured_writeback
                    .cartridge_rom_source_path()
                    .map(ToOwned::to_owned),
                captured_writeback.output_file_path().to_owned(),
                captured_writeback.save_bytes().len(),
            ));
        }

        Ok(writeback_reports)
    }
}

#[cfg(test)]
mod tests {
    use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
    use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;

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
}
