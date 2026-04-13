use crate::GbaMachine;

impl GbaMachine {
    pub fn set_execution_diagnostics_enabled(
        &mut self,
        enabled: bool,
    ) {
        self.arm7tdmi_execution_diagnostics.set_enabled(enabled);
    }

    pub(crate) fn execution_diagnostics_enabled(&self) -> bool {
        self.arm7tdmi_execution_diagnostics.enabled()
    }
}
