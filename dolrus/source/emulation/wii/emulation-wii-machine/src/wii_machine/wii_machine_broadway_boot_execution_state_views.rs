use common_errors::DolrusError;
use emulation_powerpc_broadway::BroadwayExecutionState;
#[cfg(test)]
use emulation_powerpc_core::MachineStateRegister;

use super::WiiMachine;

impl WiiMachine {
    #[cfg(test)]
    pub(crate) fn capture_broadway_boot_execution_state_for_test(
        &mut self,
        execution_state: &BroadwayExecutionState,
        call_return_value_is_available: bool,
    ) {
        self.broadway_boot_state
            .capture_execution_state(execution_state, call_return_value_is_available);
    }

    pub(crate) fn read_broadway_boot_execution_state(&self) -> Result<BroadwayExecutionState, DolrusError> {
        let mut execution_state = BroadwayExecutionState::new(
            self.broadway_boot_state.machine_state_register(),
            self.read_broadway_general_purpose_registers()?,
            self.broadway_boot_state.link_register(),
            self.broadway_boot_state.program_counter(),
        );
        self.broadway_boot_state
            .apply_captured_control_state_to_execution_state(&mut execution_state);

        Ok(execution_state)
    }

    pub(super) fn read_broadway_general_purpose_registers(&self) -> Result<[u32; 32], DolrusError> {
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
