#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineLowPowerMode {
    Halt,
    Stop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineBootCoordinatorState {
    post_boot_flag: u8,
    low_power_mode: Option<GbaMachineLowPowerMode>,
    pending_irq_entry_delay_cycles: Option<u32>,
}

impl GbaMachineBootCoordinatorState {
    pub const fn new(
        post_boot_flag: u8,
        low_power_mode: Option<GbaMachineLowPowerMode>,
        pending_irq_entry_delay_cycles: Option<u32>,
    ) -> Self {
        Self {
            post_boot_flag,
            low_power_mode,
            pending_irq_entry_delay_cycles,
        }
    }

    pub const fn post_boot_flag(&self) -> u8 {
        self.post_boot_flag
    }

    pub const fn low_power_mode(&self) -> Option<GbaMachineLowPowerMode> {
        self.low_power_mode
    }

    pub const fn pending_irq_entry_delay_cycles(&self) -> Option<u32> {
        self.pending_irq_entry_delay_cycles
    }
}
