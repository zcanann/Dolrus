use common_errors::DolrusError;
use emulation_gamecube_loader::GameCubeProgramLoadReport;
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoLaunchState};

use super::GameCubeMachine;
use crate::GameCubeMachineGekkoBootPhase;

impl GameCubeMachine {
    /// Stages the typed main DOL into MEM1 for a direct-disc boot and leaves the machine at the ready-to-run boundary.
    pub fn boot_main_dol_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
    ) -> Result<(), DolrusError> {
        if self.gekko_boot_state.boot_phase() != GameCubeMachineGekkoBootPhase::BootDol {
            return Err(DolrusError::new(format!(
                "gamecube machine can only boot the main DOL from the boot-dol phase but the current phase is {}",
                self.gekko_boot_state.boot_phase().as_str()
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
