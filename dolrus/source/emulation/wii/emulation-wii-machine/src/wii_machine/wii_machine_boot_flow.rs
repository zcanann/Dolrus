use common_errors::DolrusError;
use emulation_wii_loader::WiiProgramLoadReport;

use super::WiiMachine;
use crate::{WiiMachineApploaderMainLoopDisposition, WiiMachineApploaderPhase};

impl WiiMachine {
    /// Executes the staged apploader callbacks through close and stages the typed main DOL into MEM1.
    pub fn boot_main_dol_from_load_report(
        &mut self,
        load_report: &WiiProgramLoadReport,
        maximum_instruction_count: u64,
    ) -> Result<(), DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::Entry {
            return Err(DolrusError::new(format!(
                "wii machine can only boot the main DOL from the entry phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        self.execute_current_apploader_callback_from_main_ram_until_return(maximum_instruction_count)?;
        self.begin_apploader_init_call()?;
        self.execute_current_apploader_callback_from_main_ram_until_return(maximum_instruction_count)?;
        self.begin_apploader_main_call()?;

        loop {
            self.execute_current_apploader_callback_from_main_ram_until_return(maximum_instruction_count)?;
            if self.complete_apploader_main_call_from_load_report(load_report)? == WiiMachineApploaderMainLoopDisposition::AdvanceToClose {
                break;
            }
        }

        self.execute_current_apploader_callback_from_main_ram_until_return(maximum_instruction_count)?;
        self.complete_apploader_close_call()?;
        self.stage_main_dol_from_load_report(load_report)?;

        Ok(())
    }
}
