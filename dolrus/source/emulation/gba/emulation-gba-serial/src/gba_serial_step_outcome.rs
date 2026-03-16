#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaSerialStepOutcome {
    advanced_transfer: bool,
    transfer_ready_post_event_cycle_count: Option<u32>,
}

impl GbaSerialStepOutcome {
    pub const fn advanced_transfer(&self) -> bool {
        self.advanced_transfer
    }

    pub const fn transfer_ready_to_finish(&self) -> bool {
        self.transfer_ready_post_event_cycle_count.is_some()
    }

    pub const fn transfer_ready_post_event_cycle_count(&self) -> Option<u32> {
        self.transfer_ready_post_event_cycle_count
    }

    pub(crate) fn record_advanced_transfer(&mut self) {
        self.advanced_transfer = true;
    }

    pub(crate) fn record_transfer_ready_to_finish(
        &mut self,
        remaining_cycles_after_transfer_ready: u32,
    ) {
        self.transfer_ready_post_event_cycle_count = Some(remaining_cycles_after_transfer_ready);
    }
}
