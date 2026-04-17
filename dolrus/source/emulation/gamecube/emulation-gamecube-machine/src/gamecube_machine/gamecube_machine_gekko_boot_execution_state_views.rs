use common_errors::DolrusError;
use emulation_powerpc_gekko::GekkoExecutionState;

use super::GameCubeMachine;

impl GameCubeMachine {
    #[cfg(test)]
    pub(crate) fn gekko_boot_state(&self) -> &crate::GameCubeMachineGekkoBootState {
        &self.gekko_boot_state
    }

    #[cfg(test)]
    pub(crate) fn capture_gekko_boot_execution_state_for_test(
        &mut self,
        execution_state: &GekkoExecutionState,
        call_return_value_is_available: bool,
    ) {
        self.gekko_boot_state
            .capture_execution_state(execution_state, call_return_value_is_available);
    }

    pub(crate) fn read_gekko_boot_execution_state(&self) -> Result<GekkoExecutionState, DolrusError> {
        let mut general_purpose_registers = [0; 32];
        for register_index in 0..general_purpose_registers.len() {
            general_purpose_registers[register_index] = self.gekko_boot_state.general_purpose_register(register_index)?;
        }

        let mut execution_state = GekkoExecutionState::new(
            self.gekko_boot_state.machine_state_register(),
            general_purpose_registers,
            self.gekko_boot_state.link_register(),
            self.gekko_boot_state.program_counter(),
        );
        execution_state.set_condition_register(self.gekko_boot_state.condition_register());
        execution_state.set_count_register(self.gekko_boot_state.count_register());

        Ok(execution_state)
    }
}
