#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineExecutionDiagnosticReport {
    current_fetch_window_report: String,
    recent_control_transfer_target_windows_report: String,
}

impl GbaMachineExecutionDiagnosticReport {
    pub fn new(
        current_fetch_window_report: impl Into<String>,
        recent_control_transfer_target_windows_report: impl Into<String>,
    ) -> Self {
        Self {
            current_fetch_window_report: current_fetch_window_report.into(),
            recent_control_transfer_target_windows_report: recent_control_transfer_target_windows_report.into(),
        }
    }

    pub fn current_fetch_window_report(&self) -> &str {
        &self.current_fetch_window_report
    }

    pub fn recent_control_transfer_target_windows_report(&self) -> &str {
        &self.recent_control_transfer_target_windows_report
    }
}
