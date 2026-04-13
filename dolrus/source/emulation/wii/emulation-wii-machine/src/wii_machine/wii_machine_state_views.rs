use common_errors::DolrusError;
use emulation_powerpc_broadway::BroadwayExecutionState;
#[cfg(test)]
use emulation_powerpc_broadway::BroadwayLaunchState;

use super::WiiMachine;
#[cfg(test)]
use crate::{WiiMachineApploaderPhase, WiiMachineBroadwayBootState};

impl WiiMachine {
    #[cfg(test)]
    pub(crate) fn broadway_boot_state(&self) -> &WiiMachineBroadwayBootState {
        &self.broadway_boot_state
    }

    #[cfg(test)]
    pub(crate) fn read_main_dol_launch_state(&self) -> Result<BroadwayLaunchState, DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::MainDolReady {
            return Err(DolrusError::new(format!(
                "wii machine broadway launch state requires the main-dol-ready phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        let mut general_purpose_registers = [0; 32];
        for register_index in 0..general_purpose_registers.len() {
            general_purpose_registers[register_index] = self
                .broadway_boot_state
                .general_purpose_register(register_index)?;
        }

        Ok(BroadwayLaunchState::new(
            self.broadway_boot_state.machine_state_register(),
            general_purpose_registers,
            self.broadway_boot_state.link_register(),
            self.broadway_boot_state.program_counter(),
        ))
    }

    #[cfg(test)]
    pub(crate) fn read_main_dol_execution_state(&self) -> Result<BroadwayExecutionState, DolrusError> {
        self.read_main_dol_launch_state()
            .map(BroadwayExecutionState::from)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn read_broadway_boot_execution_state(&self) -> Result<BroadwayExecutionState, DolrusError> {
        let mut general_purpose_registers = [0; 32];
        for register_index in 0..general_purpose_registers.len() {
            general_purpose_registers[register_index] = self
                .broadway_boot_state
                .general_purpose_register(register_index)?;
        }

        Ok(BroadwayExecutionState::new(
            self.broadway_boot_state.machine_state_register(),
            general_purpose_registers,
            self.broadway_boot_state.link_register(),
            self.broadway_boot_state.program_counter(),
        ))
    }
}
