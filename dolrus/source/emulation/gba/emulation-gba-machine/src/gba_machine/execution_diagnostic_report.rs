use crate::{GbaMachine, GbaMachineExecutionDiagnosticReport};

impl GbaMachine {
    pub fn execution_diagnostic_report(&self) -> Option<GbaMachineExecutionDiagnosticReport> {
        if !self.arm7tdmi_execution_enabled || !self.execution_diagnostics_enabled() {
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
            .with_shared_callback_surface_work_ram_writes_report(self.format_arm7tdmi_shared_callback_surface_work_ram_writes())
            .with_shared_callback_surface_current_values_report(self.format_arm7tdmi_shared_callback_surface_current_values())
            .with_shared_callback_surface_data_loads_report(self.format_arm7tdmi_shared_callback_surface_data_loads())
            .with_shared_callback_surface_consumer_instruction_windows_report(self.format_arm7tdmi_shared_callback_surface_consumer_instruction_windows())
            .with_shared_callback_surface_consumer_load_provenances_report(self.format_arm7tdmi_shared_callback_surface_consumer_load_provenances())
            .with_shared_callback_surface_consumer_source_writes_report(self.format_arm7tdmi_shared_callback_surface_consumer_source_writes())
            .with_shared_callback_surface_producer_instruction_windows_report(self.format_arm7tdmi_shared_callback_surface_producer_instruction_windows())
            .with_shared_callback_surface_producer_write_provenances_report(self.format_arm7tdmi_shared_callback_surface_producer_write_provenances())
            .with_shared_callback_surface_producer_source_loads_report(self.format_arm7tdmi_shared_callback_surface_producer_source_loads())
            .with_recent_control_transfer_report(self.format_arm7tdmi_recent_control_transfer_report()),
        )
    }
}
