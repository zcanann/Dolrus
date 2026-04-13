use common_errors::DolrusError;

use super::GameCubeMachine;
use crate::GameCubeMachineApploaderBootstrapState;

impl GameCubeMachine {
    pub fn read_apploader_bootstrap_state(&self) -> Result<GameCubeMachineApploaderBootstrapState, DolrusError> {
        GameCubeMachineApploaderBootstrapState::from_boot_state_values(
            self.gekko_boot_state.boot_phase(),
            self.main_ram
                .read_u32(self.apploader_bootstrap_surface.report_stub_address())?,
            self.read_apploader_entry_function_table()?,
            self.read_apploader_transfer_request()?,
        )
    }
}
