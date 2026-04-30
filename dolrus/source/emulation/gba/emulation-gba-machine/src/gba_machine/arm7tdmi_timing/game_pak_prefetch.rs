use emulation_arm_core::ArmExecutionMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiGamePakPrefetchState {
    next_instruction_address: u32,
    prefetched_halfword_count: u8,
}

impl GbaMachineArm7tdmiGamePakPrefetchState {
    pub(super) const fn new(
        next_instruction_address: u32,
        prefetched_halfword_count: u8,
    ) -> Self {
        Self {
            next_instruction_address,
            prefetched_halfword_count,
        }
    }

    #[cfg(test)]
    pub(crate) const fn new_for_test(
        next_instruction_address: u32,
        prefetched_halfword_count: u8,
    ) -> Self {
        Self::new(next_instruction_address, prefetched_halfword_count)
    }

    pub(super) const fn consume_prefetched_halfwords(
        self,
        execution_mode: ArmExecutionMode,
        consumed_halfword_count: u8,
    ) -> Option<Self> {
        self.consume_prefetched_halfwords_with_instruction_width(execution_mode.instruction_width_bytes(), consumed_halfword_count)
    }

    pub(super) const fn consume_prefetched_halfwords_with_instruction_width(
        self,
        instruction_width_bytes: u32,
        consumed_halfword_count: u8,
    ) -> Option<Self> {
        if consumed_halfword_count >= self.prefetched_halfword_count {
            return None;
        }

        Some(Self::new(
            self.next_instruction_address
                .wrapping_add(instruction_width_bytes),
            self.prefetched_halfword_count - consumed_halfword_count,
        ))
    }

    pub(super) const fn matches(
        self,
        instruction_address: u32,
    ) -> bool {
        self.next_instruction_address == instruction_address && self.prefetched_halfword_count != 0
    }

    pub(super) const fn prefetched_halfword_count(self) -> u8 {
        self.prefetched_halfword_count
    }
}
