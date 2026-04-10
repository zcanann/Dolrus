use emulation_arm_core::ArmExecutionMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineRecentHleSoftwareInterruptEntry {
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    repeat_count: u32,
    software_interrupt_label: &'static str,
}

impl GbaMachineRecentHleSoftwareInterruptEntry {
    pub const fn new(
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        repeat_count: u32,
        software_interrupt_label: &'static str,
    ) -> Self {
        Self {
            execution_mode,
            instruction_address,
            repeat_count,
            software_interrupt_label,
        }
    }

    pub const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub const fn repeat_count(self) -> u32 {
        self.repeat_count
    }

    pub const fn software_interrupt_label(self) -> &'static str {
        self.software_interrupt_label
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineRecentHleSoftwareInterruptState {
    entries: Vec<GbaMachineRecentHleSoftwareInterruptEntry>,
}

impl GbaMachineRecentHleSoftwareInterruptState {
    pub fn new(entries: Vec<GbaMachineRecentHleSoftwareInterruptEntry>) -> Self {
        Self { entries }
    }

    pub fn entries(&self) -> &[GbaMachineRecentHleSoftwareInterruptEntry] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
