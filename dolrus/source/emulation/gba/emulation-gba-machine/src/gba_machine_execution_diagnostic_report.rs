#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineExecutionDiagnosticReport {
    register_snapshot_report: String,
    current_fetch_window_report: String,
    recent_data_load_report: String,
    recent_data_store_report: String,
    recent_general_register_write_report: String,
    current_stack_window_producer_instruction_windows_report: String,
    shared_callback_surface_work_ram_writes_report: String,
    shared_callback_surface_current_values_report: String,
    shared_callback_surface_data_loads_report: String,
    shared_callback_surface_consumer_instruction_windows_report: String,
    shared_callback_surface_consumer_load_provenances_report: String,
    shared_callback_surface_consumer_source_writes_report: String,
    shared_callback_surface_producer_instruction_windows_report: String,
    shared_callback_surface_producer_write_provenances_report: String,
    shared_callback_surface_producer_source_loads_report: String,
    recent_control_transfer_report: String,
    recent_control_transfer_target_windows_report: String,
}

impl GbaMachineExecutionDiagnosticReport {
    pub fn new(
        current_fetch_window_report: impl Into<String>,
        recent_control_transfer_target_windows_report: impl Into<String>,
    ) -> Self {
        Self {
            register_snapshot_report: String::new(),
            current_fetch_window_report: current_fetch_window_report.into(),
            recent_data_load_report: String::new(),
            recent_data_store_report: String::new(),
            recent_general_register_write_report: String::new(),
            current_stack_window_producer_instruction_windows_report: String::new(),
            shared_callback_surface_work_ram_writes_report: String::new(),
            shared_callback_surface_current_values_report: String::new(),
            shared_callback_surface_data_loads_report: String::new(),
            shared_callback_surface_consumer_instruction_windows_report: String::new(),
            shared_callback_surface_consumer_load_provenances_report: String::new(),
            shared_callback_surface_consumer_source_writes_report: String::new(),
            shared_callback_surface_producer_instruction_windows_report: String::new(),
            shared_callback_surface_producer_write_provenances_report: String::new(),
            shared_callback_surface_producer_source_loads_report: String::new(),
            recent_control_transfer_report: String::new(),
            recent_control_transfer_target_windows_report: recent_control_transfer_target_windows_report.into(),
        }
    }

    pub fn with_register_snapshot_report(
        mut self,
        register_snapshot_report: impl Into<String>,
    ) -> Self {
        self.register_snapshot_report = register_snapshot_report.into();
        self
    }

    pub fn with_recent_data_load_report(
        mut self,
        recent_data_load_report: impl Into<String>,
    ) -> Self {
        self.recent_data_load_report = recent_data_load_report.into();
        self
    }

    pub fn with_recent_data_store_report(
        mut self,
        recent_data_store_report: impl Into<String>,
    ) -> Self {
        self.recent_data_store_report = recent_data_store_report.into();
        self
    }

    pub fn with_recent_general_register_write_report(
        mut self,
        recent_general_register_write_report: impl Into<String>,
    ) -> Self {
        self.recent_general_register_write_report = recent_general_register_write_report.into();
        self
    }

    pub fn with_recent_control_transfer_report(
        mut self,
        recent_control_transfer_report: impl Into<String>,
    ) -> Self {
        self.recent_control_transfer_report = recent_control_transfer_report.into();
        self
    }

    pub fn with_current_stack_window_producer_instruction_windows_report(
        mut self,
        current_stack_window_producer_instruction_windows_report: impl Into<String>,
    ) -> Self {
        self.current_stack_window_producer_instruction_windows_report = current_stack_window_producer_instruction_windows_report.into();
        self
    }

    pub fn with_shared_callback_surface_work_ram_writes_report(
        mut self,
        shared_callback_surface_work_ram_writes_report: impl Into<String>,
    ) -> Self {
        self.shared_callback_surface_work_ram_writes_report = shared_callback_surface_work_ram_writes_report.into();
        self
    }

    pub fn with_shared_callback_surface_current_values_report(
        mut self,
        shared_callback_surface_current_values_report: impl Into<String>,
    ) -> Self {
        self.shared_callback_surface_current_values_report = shared_callback_surface_current_values_report.into();
        self
    }

    pub fn with_shared_callback_surface_data_loads_report(
        mut self,
        shared_callback_surface_data_loads_report: impl Into<String>,
    ) -> Self {
        self.shared_callback_surface_data_loads_report = shared_callback_surface_data_loads_report.into();
        self
    }

    pub fn with_shared_callback_surface_consumer_instruction_windows_report(
        mut self,
        shared_callback_surface_consumer_instruction_windows_report: impl Into<String>,
    ) -> Self {
        self.shared_callback_surface_consumer_instruction_windows_report = shared_callback_surface_consumer_instruction_windows_report.into();
        self
    }

    pub fn with_shared_callback_surface_consumer_load_provenances_report(
        mut self,
        shared_callback_surface_consumer_load_provenances_report: impl Into<String>,
    ) -> Self {
        self.shared_callback_surface_consumer_load_provenances_report = shared_callback_surface_consumer_load_provenances_report.into();
        self
    }

    pub fn with_shared_callback_surface_consumer_source_writes_report(
        mut self,
        shared_callback_surface_consumer_source_writes_report: impl Into<String>,
    ) -> Self {
        self.shared_callback_surface_consumer_source_writes_report = shared_callback_surface_consumer_source_writes_report.into();
        self
    }

    pub fn with_shared_callback_surface_producer_instruction_windows_report(
        mut self,
        shared_callback_surface_producer_instruction_windows_report: impl Into<String>,
    ) -> Self {
        self.shared_callback_surface_producer_instruction_windows_report = shared_callback_surface_producer_instruction_windows_report.into();
        self
    }

    pub fn with_shared_callback_surface_producer_write_provenances_report(
        mut self,
        shared_callback_surface_producer_write_provenances_report: impl Into<String>,
    ) -> Self {
        self.shared_callback_surface_producer_write_provenances_report = shared_callback_surface_producer_write_provenances_report.into();
        self
    }

    pub fn with_shared_callback_surface_producer_source_loads_report(
        mut self,
        shared_callback_surface_producer_source_loads_report: impl Into<String>,
    ) -> Self {
        self.shared_callback_surface_producer_source_loads_report = shared_callback_surface_producer_source_loads_report.into();
        self
    }

    pub fn register_snapshot_report(&self) -> &str {
        &self.register_snapshot_report
    }

    pub fn current_fetch_window_report(&self) -> &str {
        &self.current_fetch_window_report
    }

    pub fn recent_data_load_report(&self) -> &str {
        &self.recent_data_load_report
    }

    pub fn recent_data_store_report(&self) -> &str {
        &self.recent_data_store_report
    }

    pub fn recent_general_register_write_report(&self) -> &str {
        &self.recent_general_register_write_report
    }

    pub fn current_stack_window_producer_instruction_windows_report(&self) -> &str {
        &self.current_stack_window_producer_instruction_windows_report
    }

    pub fn shared_callback_surface_work_ram_writes_report(&self) -> &str {
        &self.shared_callback_surface_work_ram_writes_report
    }

    pub fn shared_callback_surface_current_values_report(&self) -> &str {
        &self.shared_callback_surface_current_values_report
    }

    pub fn shared_callback_surface_data_loads_report(&self) -> &str {
        &self.shared_callback_surface_data_loads_report
    }

    pub fn shared_callback_surface_consumer_instruction_windows_report(&self) -> &str {
        &self.shared_callback_surface_consumer_instruction_windows_report
    }

    pub fn shared_callback_surface_consumer_load_provenances_report(&self) -> &str {
        &self.shared_callback_surface_consumer_load_provenances_report
    }

    pub fn shared_callback_surface_consumer_source_writes_report(&self) -> &str {
        &self.shared_callback_surface_consumer_source_writes_report
    }

    pub fn shared_callback_surface_producer_instruction_windows_report(&self) -> &str {
        &self.shared_callback_surface_producer_instruction_windows_report
    }

    pub fn shared_callback_surface_producer_write_provenances_report(&self) -> &str {
        &self.shared_callback_surface_producer_write_provenances_report
    }

    pub fn shared_callback_surface_producer_source_loads_report(&self) -> &str {
        &self.shared_callback_surface_producer_source_loads_report
    }

    pub fn recent_control_transfer_report(&self) -> &str {
        &self.recent_control_transfer_report
    }

    pub fn recent_control_transfer_target_windows_report(&self) -> &str {
        &self.recent_control_transfer_target_windows_report
    }
}
