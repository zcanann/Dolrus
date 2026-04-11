use crate::{GbaMachine, GbaMachineExecutionDiagnosticReport};

impl GbaMachine {
    pub fn execution_diagnostic_report(&self) -> Option<GbaMachineExecutionDiagnosticReport> {
        if !self.arm7tdmi_execution_enabled {
            return None;
        }

        Some(GbaMachineExecutionDiagnosticReport::new(
            self.format_arm7tdmi_current_fetch_window(),
            self.format_arm7tdmi_recent_control_transfer_target_windows(),
        ))
    }
}
