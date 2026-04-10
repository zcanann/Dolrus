use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineLowPowerState {
    Halt,
    Stop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineRuntimeState {
    execution_enabled: bool,
    current_instruction_address: Option<u32>,
    execution_mode: ArmExecutionMode,
    privilege_mode: ArmPrivilegeMode,
    irq_disabled: bool,
    low_power_state: Option<GbaMachineLowPowerState>,
    pending_no_bios_intr_wait_interrupt_mask: Option<u16>,
    master_interrupt_enable_raw_value: u16,
    interrupt_enable_raw_value: u16,
    interrupt_request_raw_value: u16,
    post_boot_flag: u8,
}

impl GbaMachineRuntimeState {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        execution_enabled: bool,
        current_instruction_address: Option<u32>,
        execution_mode: ArmExecutionMode,
        privilege_mode: ArmPrivilegeMode,
        irq_disabled: bool,
        low_power_state: Option<GbaMachineLowPowerState>,
        pending_no_bios_intr_wait_interrupt_mask: Option<u16>,
        master_interrupt_enable_raw_value: u16,
        interrupt_enable_raw_value: u16,
        interrupt_request_raw_value: u16,
        post_boot_flag: u8,
    ) -> Self {
        Self {
            execution_enabled,
            current_instruction_address,
            execution_mode,
            privilege_mode,
            irq_disabled,
            low_power_state,
            pending_no_bios_intr_wait_interrupt_mask,
            master_interrupt_enable_raw_value,
            interrupt_enable_raw_value,
            interrupt_request_raw_value,
            post_boot_flag,
        }
    }

    pub const fn execution_enabled(self) -> bool {
        self.execution_enabled
    }

    pub const fn current_instruction_address(self) -> Option<u32> {
        self.current_instruction_address
    }

    pub const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub const fn privilege_mode(self) -> ArmPrivilegeMode {
        self.privilege_mode
    }

    pub const fn irq_disabled(self) -> bool {
        self.irq_disabled
    }

    pub const fn low_power_state(self) -> Option<GbaMachineLowPowerState> {
        self.low_power_state
    }

    pub const fn pending_no_bios_intr_wait_interrupt_mask(self) -> Option<u16> {
        self.pending_no_bios_intr_wait_interrupt_mask
    }

    pub const fn master_interrupt_enable_raw_value(self) -> u16 {
        self.master_interrupt_enable_raw_value
    }

    pub const fn interrupt_enable_raw_value(self) -> u16 {
        self.interrupt_enable_raw_value
    }

    pub const fn interrupt_request_raw_value(self) -> u16 {
        self.interrupt_request_raw_value
    }

    pub const fn post_boot_flag(self) -> u8 {
        self.post_boot_flag
    }
}
