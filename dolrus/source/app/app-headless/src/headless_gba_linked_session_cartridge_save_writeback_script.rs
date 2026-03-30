use std::fs;

use common_errors::DolrusError;

use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport;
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
}
