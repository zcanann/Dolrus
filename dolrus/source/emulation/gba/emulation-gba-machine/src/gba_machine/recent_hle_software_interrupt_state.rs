use common_errors::DolrusError;

use super::GbaMachine;
use crate::GbaMachineRecentHleSoftwareInterruptState;

impl GbaMachine {
    pub fn recent_hle_software_interrupt_state(&self) -> Result<GbaMachineRecentHleSoftwareInterruptState, DolrusError> {
        Ok(self
            .arm7tdmi_execution_diagnostics
            .recent_hle_software_interrupt_state())
    }
}
