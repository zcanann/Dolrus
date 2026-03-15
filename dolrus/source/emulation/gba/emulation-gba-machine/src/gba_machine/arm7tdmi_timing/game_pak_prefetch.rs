use emulation_arm_core::ArmExecutionMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiGamePakPrefetchState {
    execution_mode: ArmExecutionMode,
    next_instruction_address: u32,
    prefetched_instruction_fetch_count: u8,
}

impl GbaMachineArm7tdmiGamePakPrefetchState {
    pub(super) const fn new(
        next_instruction_address: u32,
        execution_mode: ArmExecutionMode,
        prefetched_instruction_fetch_count: u8,
    ) -> Self {
        Self {
            execution_mode,
            next_instruction_address,
            prefetched_instruction_fetch_count,
        }
    }

    pub(super) const fn consume_prefetched_instruction_fetch(self) -> Option<Self> {
        if self.prefetched_instruction_fetch_count <= 1 {
            return None;
        }

        Some(Self::new(
            self.next_instruction_address
                .wrapping_add(self.execution_mode.instruction_width_bytes()),
            self.execution_mode,
            self.prefetched_instruction_fetch_count - 1,
        ))
    }

    pub(super) fn matches(
        self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> bool {
        self.execution_mode == execution_mode && self.next_instruction_address == instruction_address && self.prefetched_instruction_fetch_count != 0
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn next_instruction_address(self) -> u32 {
        self.next_instruction_address
    }

    pub(super) const fn prefetched_instruction_fetch_count(self) -> u8 {
        self.prefetched_instruction_fetch_count
    }
}
