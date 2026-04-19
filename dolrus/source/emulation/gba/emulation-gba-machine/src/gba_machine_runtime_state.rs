use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMachineLowPowerState {
    Halt,
    Stop,
}

#[derive(Clone, Copy, Debug)]
pub struct GbaMachineRuntimeState {
    execution_enabled: bool,
    current_instruction_address: Option<u32>,
    execution_mode: ArmExecutionMode,
    privilege_mode: ArmPrivilegeMode,
    irq_disabled: bool,
    low_power_state: Option<GbaMachineLowPowerState>,
    pending_no_bios_intr_wait_interrupt_mask: Option<u16>,
    no_bios_irq_acknowledge_flags_raw_value: u16,
    no_bios_irq_handler_pointer_raw_value: u32,
    shared_callback_gate_byte_raw_value: u8,
    shared_callback_alternate_stack_word_raw_value: u32,
    shared_callback_saved_stack_word_raw_value: u32,
    shared_callback_saved_context_word_raw_value: u32,
    shared_callback_entry_word_raw_value: u32,
    shared_callback_counter_halfword_raw_value: u16,
    master_interrupt_enable_raw_value: u16,
    interrupt_enable_raw_value: u16,
    interrupt_request_raw_value: u16,
    post_boot_flag: u8,
}

impl PartialEq for GbaMachineRuntimeState {
    fn eq(
        &self,
        other: &Self,
    ) -> bool {
        self.execution_enabled == other.execution_enabled
            && self.current_instruction_address == other.current_instruction_address
            && self.execution_mode == other.execution_mode
            && self.privilege_mode == other.privilege_mode
            && self.irq_disabled == other.irq_disabled
            && self.low_power_state == other.low_power_state
            && self.pending_no_bios_intr_wait_interrupt_mask == other.pending_no_bios_intr_wait_interrupt_mask
            && self.master_interrupt_enable_raw_value == other.master_interrupt_enable_raw_value
            && self.interrupt_enable_raw_value == other.interrupt_enable_raw_value
            && self.interrupt_request_raw_value == other.interrupt_request_raw_value
            && self.post_boot_flag == other.post_boot_flag
    }
}

impl Eq for GbaMachineRuntimeState {}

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
        no_bios_irq_acknowledge_flags_raw_value: u16,
        no_bios_irq_handler_pointer_raw_value: u32,
        shared_callback_gate_byte_raw_value: u8,
        shared_callback_alternate_stack_word_raw_value: u32,
        shared_callback_saved_stack_word_raw_value: u32,
        shared_callback_saved_context_word_raw_value: u32,
        shared_callback_entry_word_raw_value: u32,
        shared_callback_counter_halfword_raw_value: u16,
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
            no_bios_irq_acknowledge_flags_raw_value,
            no_bios_irq_handler_pointer_raw_value,
            shared_callback_gate_byte_raw_value,
            shared_callback_alternate_stack_word_raw_value,
            shared_callback_saved_stack_word_raw_value,
            shared_callback_saved_context_word_raw_value,
            shared_callback_entry_word_raw_value,
            shared_callback_counter_halfword_raw_value,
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

    pub const fn no_bios_irq_acknowledge_flags_raw_value(self) -> u16 {
        self.no_bios_irq_acknowledge_flags_raw_value
    }

    pub const fn no_bios_irq_handler_pointer_raw_value(self) -> u32 {
        self.no_bios_irq_handler_pointer_raw_value
    }

    pub const fn shared_callback_gate_byte_raw_value(self) -> u8 {
        self.shared_callback_gate_byte_raw_value
    }

    pub const fn shared_callback_alternate_stack_word_raw_value(self) -> u32 {
        self.shared_callback_alternate_stack_word_raw_value
    }

    pub const fn shared_callback_saved_stack_word_raw_value(self) -> u32 {
        self.shared_callback_saved_stack_word_raw_value
    }

    pub const fn shared_callback_saved_context_word_raw_value(self) -> u32 {
        self.shared_callback_saved_context_word_raw_value
    }

    pub const fn shared_callback_entry_word_raw_value(self) -> u32 {
        self.shared_callback_entry_word_raw_value
    }

    pub const fn shared_callback_counter_halfword_raw_value(self) -> u16 {
        self.shared_callback_counter_halfword_raw_value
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
