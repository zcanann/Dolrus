use common_errors::DolrusError;

use super::GameCubeMachine;
use crate::GameCubeMachineApploaderBootstrapState;
#[cfg(test)]
use crate::{GameCubeMachineApploaderCallbackCompletionState, GameCubeMachineApploaderCallbackState};

impl GameCubeMachine {
    #[cfg(test)]
    pub(crate) fn read_apploader_callback_completion_state(&self) -> Result<GameCubeMachineApploaderCallbackCompletionState, DolrusError> {
        GameCubeMachineApploaderCallbackCompletionState::from_boot_state_values(
            self.gekko_boot_state.boot_phase(),
            self.gekko_boot_state.machine_state_register(),
            self.gekko_boot_state.general_purpose_register(1)?,
            self.gekko_boot_state.general_purpose_register(2)?,
            self.gekko_boot_state.general_purpose_register(3)?,
            self.gekko_boot_state.general_purpose_register(13)?,
            self.gekko_boot_state.call_return_value_is_available(),
            self.gekko_boot_state.link_register(),
            self.gekko_boot_state.program_counter(),
        )
    }

    #[cfg(test)]
    pub(crate) fn read_apploader_callback_state(&self) -> Result<GameCubeMachineApploaderCallbackState, DolrusError> {
        GameCubeMachineApploaderCallbackState::from_boot_state_values(
            self.gekko_boot_state.boot_phase(),
            self.gekko_boot_state.machine_state_register(),
            self.gekko_boot_state.general_purpose_register(1)?,
            self.gekko_boot_state.general_purpose_register(2)?,
            self.gekko_boot_state.general_purpose_register(3)?,
            self.gekko_boot_state.general_purpose_register(4)?,
            self.gekko_boot_state.general_purpose_register(5)?,
            self.gekko_boot_state.general_purpose_register(13)?,
            self.gekko_boot_state.call_return_value_is_available(),
            self.gekko_boot_state.link_register(),
            self.gekko_boot_state.program_counter(),
            self.apploader_bootstrap_surface,
            self.read_apploader_entry_function_table()?,
        )
    }

    pub(crate) fn read_apploader_bootstrap_state(&self) -> Result<GameCubeMachineApploaderBootstrapState, DolrusError> {
        GameCubeMachineApploaderBootstrapState::from_boot_state_values(
            self.gekko_boot_state.boot_phase(),
            self.main_ram
                .read_u32(self.apploader_bootstrap_surface.report_stub_address())?,
            self.read_apploader_entry_function_table()?,
            self.read_apploader_transfer_request()?,
        )
    }
}
