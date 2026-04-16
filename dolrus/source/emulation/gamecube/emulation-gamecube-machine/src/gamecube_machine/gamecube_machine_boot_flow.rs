use common_errors::DolrusError;
use emulation_common_loader::boot_gc_wii_main_dol_from_apploader;
use emulation_gamecube_loader::GameCubeProgramLoadReport;
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoLaunchState};

use super::GameCubeMachine;
use crate::GameCubeMachineGekkoBootPhase;

impl GameCubeMachine {
    /// Executes the staged apploader callbacks through close and stages the typed main DOL into MEM1.
    pub fn boot_main_dol_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
        maximum_instruction_count: u64,
    ) -> Result<(), DolrusError> {
        let current_phase = self.gekko_boot_state.boot_phase();
        boot_gc_wii_main_dol_from_apploader(
            "gamecube machine",
            current_phase.as_str(),
            current_phase == GameCubeMachineGekkoBootPhase::Entry,
            maximum_instruction_count,
            self,
            |machine, instruction_count| {
                machine.execute_current_apploader_callback_from_main_ram_until_return(instruction_count)?;
                Ok(())
            },
            |machine| machine.begin_apploader_init_call(),
            |machine| machine.begin_apploader_main_call(),
            |machine| {
                Ok(machine.complete_apploader_main_call_from_load_report(load_report)? == crate::GameCubeMachineApploaderMainLoopDisposition::AdvanceToClose)
            },
            |machine| {
                machine.complete_apploader_close_call()?;
                Ok(())
            },
            |machine| machine.stage_main_dol_from_load_report(load_report),
        )
    }

    /// Executes the staged apploader boot flow and returns the typed Gekko launch state at the ready boundary.
    pub fn boot_main_dol_launch_state_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
        maximum_instruction_count: u64,
    ) -> Result<GekkoLaunchState, DolrusError> {
        self.boot_main_dol_from_load_report(load_report, maximum_instruction_count)?;
        self.read_main_dol_launch_state()
    }

    /// Executes the staged apploader boot flow and returns a CPU-owned Gekko execution state for the ready boundary.
    pub fn boot_main_dol_execution_state_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
        maximum_instruction_count: u64,
    ) -> Result<GekkoExecutionState, DolrusError> {
        self.boot_main_dol_from_load_report(load_report, maximum_instruction_count)?;
        self.read_main_dol_execution_state()
    }
}
