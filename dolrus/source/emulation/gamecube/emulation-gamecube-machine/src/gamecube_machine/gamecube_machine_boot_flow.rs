use common_errors::DolrusError;
use emulation_gamecube_loader::GameCubeProgramLoadReport;
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoLaunchState};

use super::GameCubeMachine;
use crate::{GameCubeMachineApploaderMainLoopDisposition, GameCubeMachineGekkoBootPhase};

impl GameCubeMachine {
    /// Executes the staged apploader callbacks through close and stages the typed main DOL into MEM1.
    pub fn boot_main_dol_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
        maximum_instruction_count: u64,
    ) -> Result<(), DolrusError> {
        if self.gekko_boot_state.boot_phase() != GameCubeMachineGekkoBootPhase::Entry {
            return Err(DolrusError::new(format!(
                "gamecube machine can only boot the main DOL from the entry phase but the current phase is {}",
                self.gekko_boot_state.boot_phase().as_str()
            )));
        }

        self.execute_current_apploader_callback_from_main_ram_until_return(maximum_instruction_count)?;
        self.begin_apploader_init_call()?;
        self.execute_current_apploader_callback_from_main_ram_until_return(maximum_instruction_count)?;
        self.begin_apploader_main_call()?;

        loop {
            self.execute_current_apploader_callback_from_main_ram_until_return(maximum_instruction_count)?;
            if self.complete_apploader_main_call_from_load_report(load_report)? == GameCubeMachineApploaderMainLoopDisposition::AdvanceToClose {
                break;
            }
        }

        self.execute_current_apploader_callback_from_main_ram_until_return(maximum_instruction_count)?;
        self.complete_apploader_close_call()?;
        self.stage_main_dol_from_load_report(load_report)?;

        Ok(())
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
        self.boot_main_dol_launch_state_from_load_report(load_report, maximum_instruction_count)
            .map(GekkoExecutionState::from)
    }
}
