use common_errors::DolrusError;
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoLaunchState};

use super::GameCubeMachine;
use crate::{GameCubeMachineGekkoBootPhase, GameCubeMachineMainDolHandoffState};

impl GameCubeMachine {
    pub fn read_main_dol_launch_state(&self) -> Result<GekkoLaunchState, DolrusError> {
        if self.gekko_boot_state.boot_phase() != GameCubeMachineGekkoBootPhase::MainDolReady {
            return Err(DolrusError::new(format!(
                "gamecube machine gekko launch state requires the main-dol-ready phase but the current phase is {}",
                self.gekko_boot_state.boot_phase().as_str()
            )));
        }
        let handoff_state = self.validate_main_dol_launch_boundary()?;

        let mut general_purpose_registers = [0; 32];
        for register_index in 0..general_purpose_registers.len() {
            general_purpose_registers[register_index] = self.gekko_boot_state.general_purpose_register(register_index)?;
        }

        Ok(GekkoLaunchState::new(
            handoff_state.machine_state_register(),
            general_purpose_registers,
            self.gekko_boot_state.link_register(),
            handoff_state.entry_point_address(),
        ))
    }

    pub fn read_main_dol_execution_state(&self) -> Result<GekkoExecutionState, DolrusError> {
        let mut execution_state = GekkoExecutionState::from(self.read_main_dol_launch_state()?);
        execution_state.set_condition_register(self.gekko_boot_state.condition_register());
        execution_state.set_count_register(self.gekko_boot_state.count_register());
        Ok(execution_state)
    }

    fn validate_main_dol_launch_boundary(&self) -> Result<GameCubeMachineMainDolHandoffState, DolrusError> {
        let handoff_state = self.read_main_dol_handoff_state()?;
        self.read_apploader_bootstrap_state()?;
        self.validate_retained_ipl_bootstrap_state()?;
        self.validate_staged_main_dol_payload()?;
        Ok(handoff_state)
    }

    pub(crate) fn read_main_dol_handoff_state(&self) -> Result<GameCubeMachineMainDolHandoffState, DolrusError> {
        GameCubeMachineMainDolHandoffState::from_boot_state_values(
            self.gekko_boot_state.boot_phase(),
            self.gekko_boot_state.machine_state_register(),
            self.expected_machine_state_register,
            self.gekko_boot_state.general_purpose_register(1)?,
            self.gekko_boot_state.general_purpose_register(2)?,
            self.gekko_boot_state.general_purpose_register(3)?,
            self.gekko_boot_state.general_purpose_register(13)?,
            self.expected_stack_pointer_register_value,
            self.expected_small_data_area2_base_register_value,
            self.expected_small_data_area_base_register_value,
            self.main_dol_image.entry_point_address(),
            self.gekko_boot_state.call_return_value_is_available(),
            self.gekko_boot_state.link_register(),
            self.gekko_boot_state.program_counter(),
        )
    }

    #[cfg(test)]
    pub(crate) fn capture_main_dol_execution_state(
        &mut self,
        execution_state: &GekkoExecutionState,
    ) {
        self.capture_gekko_boot_execution_state_for_test(execution_state, false);
    }
}
