#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaCartridgeGamePakInterruptRequest {
    requested: bool,
    additional_irq_entry_delay_cycles: u32,
}

impl GbaCartridgeGamePakInterruptRequest {
    pub const fn none() -> Self {
        Self {
            requested: false,
            additional_irq_entry_delay_cycles: 0,
        }
    }

    pub const fn requested_with_additional_irq_entry_delay_cycles(additional_irq_entry_delay_cycles: u32) -> Self {
        Self {
            requested: true,
            additional_irq_entry_delay_cycles,
        }
    }

    pub const fn requested(self) -> bool {
        self.requested
    }

    pub const fn additional_irq_entry_delay_cycles(self) -> u32 {
        self.additional_irq_entry_delay_cycles
    }

    pub const fn merge_with_later(
        self,
        later_request: Self,
    ) -> Self {
        if self.requested {
            return self;
        }

        later_request
    }
}
