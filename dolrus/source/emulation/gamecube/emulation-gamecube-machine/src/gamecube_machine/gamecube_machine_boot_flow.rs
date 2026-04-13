use common_errors::DolrusError;
use emulation_gamecube_loader::GameCubeProgramLoadReport;
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoLaunchState};

use super::GameCubeMachine;
use crate::GameCubeMachineGekkoBootPhase;

impl GameCubeMachine {
    /// Short-circuits from apploader entry bootstrap to a staged main DOL until the full GC apploader callback flow exists.
    pub fn boot_main_dol_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
    ) -> Result<(), DolrusError> {
        let current_phase = self.gekko_boot_state.boot_phase();
        if current_phase != GameCubeMachineGekkoBootPhase::Entry && current_phase != GameCubeMachineGekkoBootPhase::BootDol {
            return Err(DolrusError::new(format!(
                "gamecube machine can only boot the main DOL from the entry or boot-dol phases but the current phase is {}",
                current_phase.as_str()
            )));
        }

        self.stage_main_dol_from_load_report(load_report)
    }

    /// Stages the typed main DOL and returns the typed Gekko launch state at the ready boundary.
    pub fn boot_main_dol_launch_state_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
    ) -> Result<GekkoLaunchState, DolrusError> {
        self.boot_main_dol_from_load_report(load_report)?;
        self.read_main_dol_launch_state()
    }

    /// Stages the typed main DOL and returns a CPU-owned Gekko execution state for the ready boundary.
    pub fn boot_main_dol_execution_state_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
    ) -> Result<GekkoExecutionState, DolrusError> {
        self.boot_main_dol_launch_state_from_load_report(load_report)
            .map(GekkoExecutionState::from)
    }
}
