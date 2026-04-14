use common_errors::DolrusError;
use emulation_powerpc_broadway::{BroadwayExecutionState, BroadwayLaunchState};
#[cfg(test)]
use emulation_powerpc_core::MachineStateRegister;

use super::WiiMachine;
use crate::{WiiMachineApploaderPhase, WiiMachineMainDolHandoffState};

impl WiiMachine {
    pub fn read_main_dol_launch_state(&self) -> Result<BroadwayLaunchState, DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::MainDolReady {
            return Err(DolrusError::new(format!(
                "wii machine broadway launch state requires the main-dol-ready phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }
        self.validate_main_dol_launch_boundary()?;

        Ok(BroadwayLaunchState::new(
            self.broadway_boot_state.machine_state_register(),
            self.read_broadway_general_purpose_registers()?,
            self.broadway_boot_state.link_register(),
            self.broadway_boot_state.program_counter(),
        ))
    }

    pub fn read_main_dol_execution_state(&self) -> Result<BroadwayExecutionState, DolrusError> {
        self.read_main_dol_launch_state()
            .map(BroadwayExecutionState::from)
    }

    fn validate_main_dol_launch_boundary(&self) -> Result<(), DolrusError> {
        self.read_main_dol_handoff_state()?;
        self.read_apploader_bootstrap_state()?;
        self.read_bootstrap_file_system_table_layout()?;
        self.read_bootstrap_disc_partition_handoff()?;
        self.read_bootstrap_system_configuration()?;
        self.validate_staged_main_dol_payload()?;
        Ok(())
    }

    pub(crate) fn read_main_dol_handoff_state(&self) -> Result<WiiMachineMainDolHandoffState, DolrusError> {
        WiiMachineMainDolHandoffState::from_boot_state_values(
            self.broadway_boot_state.apploader_phase(),
            self.broadway_boot_state.machine_state_register(),
            self.broadway_boot_state.boot_machine_state_register(),
            self.broadway_boot_state.general_purpose_register(1)?,
            self.broadway_boot_state.general_purpose_register(3)?,
            self.broadway_boot_state.boot_main_dol_entry_point_address(),
            self.broadway_boot_state.call_return_value_is_available(),
            self.broadway_boot_state.link_register(),
            self.broadway_boot_state.program_counter(),
        )
    }

    pub(crate) fn read_broadway_boot_execution_state(&self) -> Result<BroadwayExecutionState, DolrusError> {
        Ok(BroadwayExecutionState::new(
            self.broadway_boot_state.machine_state_register(),
            self.read_broadway_general_purpose_registers()?,
            self.broadway_boot_state.link_register(),
            self.broadway_boot_state.program_counter(),
        ))
    }

    fn read_broadway_general_purpose_registers(&self) -> Result<[u32; 32], DolrusError> {
        let mut general_purpose_registers = [0; 32];
        for register_index in 0..general_purpose_registers.len() {
            general_purpose_registers[register_index] = self
                .broadway_boot_state
                .general_purpose_register(register_index)?;
        }

        Ok(general_purpose_registers)
    }

    #[cfg(test)]
    pub(crate) fn recapture_broadway_boot_execution_state_for_test(
        &mut self,
        call_return_value_is_available: bool,
    ) -> Result<(), DolrusError> {
        let execution_state = self.read_broadway_boot_execution_state()?;
        self.broadway_boot_state
            .capture_execution_state(&execution_state, call_return_value_is_available);
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn capture_main_dol_execution_state(
        &mut self,
        execution_state: &BroadwayExecutionState,
    ) {
        self.broadway_boot_state
            .capture_execution_state(execution_state, false);
    }

    #[cfg(test)]
    pub(crate) fn recapture_broadway_boot_execution_state_with_machine_state_register_for_test(
        &mut self,
        machine_state_register: MachineStateRegister,
        call_return_value_is_available: bool,
    ) -> Result<(), DolrusError> {
        let mut execution_state = self.read_broadway_boot_execution_state()?;
        execution_state.set_machine_state_register(machine_state_register);
        self.broadway_boot_state
            .capture_execution_state(&execution_state, call_return_value_is_available);
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn recapture_broadway_boot_execution_state_with_entry_point_for_test(
        &mut self,
        entry_point_address: u32,
        call_return_value_is_available: bool,
    ) -> Result<(), DolrusError> {
        let mut execution_state = self.read_broadway_boot_execution_state()?;
        execution_state.set_general_purpose_register(3, entry_point_address)?;
        execution_state.set_program_counter(entry_point_address);
        self.broadway_boot_state
            .capture_execution_state(&execution_state, call_return_value_is_available);
        Ok(())
    }
}
