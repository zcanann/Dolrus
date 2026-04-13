use common_errors::DolrusError;

use super::GbaMachine;
use crate::GbaMachineRecentHleSoftwareInterruptState;

impl GbaMachine {
    pub fn recent_hle_software_interrupt_state(&self) -> Result<GbaMachineRecentHleSoftwareInterruptState, DolrusError> {
        if !self.execution_diagnostics_enabled() {
            return Ok(GbaMachineRecentHleSoftwareInterruptState::default());
        }

        Ok(self
            .arm7tdmi_execution_diagnostics
            .recent_hle_software_interrupt_state())
    }
}
