use common_errors::DolrusError;
use emulation_common_loader::boot_gc_wii_main_dol_from_apploader;
use emulation_powerpc_broadway::{BroadwayExecutionState, BroadwayLaunchState};
use emulation_wii_loader::WiiProgramLoadReport;

use super::WiiMachine;
use crate::WiiMachineApploaderPhase;

impl WiiMachine {
    /// Executes the staged apploader callbacks through close and stages the typed main DOL into MEM1.
    pub fn boot_main_dol_from_load_report(
        &mut self,
        load_report: &WiiProgramLoadReport,
        maximum_instruction_count: u64,
    ) -> Result<(), DolrusError> {
        let current_phase = self.broadway_boot_state.apploader_phase();
        boot_gc_wii_main_dol_from_apploader(
            "wii machine",
            current_phase.as_str(),
            current_phase == WiiMachineApploaderPhase::Entry,
            maximum_instruction_count,
            self,
            |machine, instruction_count| {
                machine.execute_current_apploader_callback_from_main_ram_until_return(instruction_count)?;
                Ok(())
            },
            |machine| machine.begin_apploader_init_call(),
            |machine| machine.begin_apploader_main_call(),
            |machine| Ok(machine.complete_apploader_main_call_from_load_report(load_report)? == crate::WiiMachineApploaderMainLoopDisposition::AdvanceToClose),
            |machine| {
                machine.complete_apploader_close_call()?;
                Ok(())
            },
            |machine| machine.stage_main_dol_from_load_report(load_report),
        )
    }

    /// Executes the staged apploader boot flow and returns the typed Broadway launch state at the main-DOL-ready boundary.
    pub fn boot_main_dol_launch_state_from_load_report(
        &mut self,
        load_report: &WiiProgramLoadReport,
        maximum_instruction_count: u64,
    ) -> Result<BroadwayLaunchState, DolrusError> {
        self.boot_main_dol_from_load_report(load_report, maximum_instruction_count)?;
        self.read_main_dol_launch_state()
    }

    /// Executes the staged apploader boot flow and returns a CPU-owned Broadway execution state for the staged main DOL.
    pub fn boot_main_dol_execution_state_from_load_report(
        &mut self,
        load_report: &WiiProgramLoadReport,
        maximum_instruction_count: u64,
    ) -> Result<BroadwayExecutionState, DolrusError> {
        self.boot_main_dol_from_load_report(load_report, maximum_instruction_count)?;
        self.read_main_dol_execution_state()
    }
}
