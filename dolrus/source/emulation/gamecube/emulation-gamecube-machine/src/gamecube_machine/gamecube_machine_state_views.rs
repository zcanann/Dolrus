use common_errors::DolrusError;
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoLaunchState};

use super::GameCubeMachine;
use crate::GameCubeMachineGekkoBootPhase;

impl GameCubeMachine {
    #[cfg(test)]
    pub(crate) fn gekko_boot_state(&self) -> &crate::GameCubeMachineGekkoBootState {
        &self.gekko_boot_state
    }

    pub fn read_main_dol_launch_state(&self) -> Result<GekkoLaunchState, DolrusError> {
        if self.gekko_boot_state.boot_phase() != GameCubeMachineGekkoBootPhase::MainDolReady {
            return Err(DolrusError::new(format!(
                "gamecube machine gekko launch state requires the main-dol-ready phase but the current phase is {}",
                self.gekko_boot_state.boot_phase().as_str()
            )));
        }
        self.validate_staged_main_dol_payload()?;

        let mut general_purpose_registers = [0; 32];
        for register_index in 0..general_purpose_registers.len() {
            general_purpose_registers[register_index] = self.gekko_boot_state.general_purpose_register(register_index)?;
        }

        Ok(GekkoLaunchState::new(
            self.gekko_boot_state.machine_state_register(),
            general_purpose_registers,
            self.gekko_boot_state.link_register(),
            self.gekko_boot_state.program_counter(),
        ))
    }

    pub fn read_main_dol_execution_state(&self) -> Result<GekkoExecutionState, DolrusError> {
        self.read_main_dol_launch_state().map(GekkoExecutionState::from)
    }

    #[cfg(test)]
    pub(crate) fn capture_main_dol_execution_state(
        &mut self,
        execution_state: &GekkoExecutionState,
    ) {
        self.gekko_boot_state
            .capture_execution_state(execution_state, false);
    }

    pub(crate) fn read_gekko_boot_execution_state(&self) -> Result<GekkoExecutionState, DolrusError> {
        let mut general_purpose_registers = [0; 32];
        for register_index in 0..general_purpose_registers.len() {
            general_purpose_registers[register_index] = self.gekko_boot_state.general_purpose_register(register_index)?;
        }

        Ok(GekkoExecutionState::new(
            self.gekko_boot_state.machine_state_register(),
            general_purpose_registers,
            self.gekko_boot_state.link_register(),
            self.gekko_boot_state.program_counter(),
        ))
    }
}
