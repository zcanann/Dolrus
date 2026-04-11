use crate::{GbaMachine, GbaMachineExecutionDiagnosticReport};

impl GbaMachine {
    pub fn execution_diagnostic_report(&self) -> Option<GbaMachineExecutionDiagnosticReport> {
        if !self.arm7tdmi_execution_enabled {
            return None;
        }

        Some(
            GbaMachineExecutionDiagnosticReport::new(
                self.format_arm7tdmi_current_fetch_window(),
                self.format_arm7tdmi_recent_control_transfer_target_windows(),
            )
            .with_register_snapshot_report(self.format_arm7tdmi_register_snapshot_report())
            .with_recent_data_load_report(self.format_arm7tdmi_recent_data_load_report())
            .with_recent_data_store_report(self.format_arm7tdmi_recent_data_store_report())
            .with_recent_general_register_write_report(self.format_arm7tdmi_recent_general_register_write_report())
            .with_current_stack_window_producer_instruction_windows_report(self.format_arm7tdmi_current_stack_window_producer_instruction_windows())
            .with_current_stack_window_producer_write_provenance_report(self.format_arm7tdmi_current_stack_window_producer_write_provenances())
            .with_current_stack_window_producer_source_loads_report(self.format_arm7tdmi_current_stack_window_producer_source_loads())
            .with_recent_control_transfer_report(self.format_arm7tdmi_recent_control_transfer_report()),
        )
    }
}
