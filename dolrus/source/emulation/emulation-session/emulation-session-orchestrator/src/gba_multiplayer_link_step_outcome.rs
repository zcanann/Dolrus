#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMultiplayerLinkStepOutcome {
    completed_transfer_post_event_cycle_count: Option<u32>,
    propagated_master_transfer_start: bool,
}

impl GbaMultiplayerLinkStepOutcome {
    pub const fn completed_transfer(&self) -> bool {
        self.completed_transfer_post_event_cycle_count.is_some()
    }

    pub const fn completed_transfer_post_event_cycle_count(&self) -> Option<u32> {
        self.completed_transfer_post_event_cycle_count
    }

    pub const fn propagated_master_transfer_start(&self) -> bool {
        self.propagated_master_transfer_start
    }

    pub(crate) fn record_completed_transfer(
        &mut self,
        remaining_cycles_after_completion: u32,
    ) {
        self.completed_transfer_post_event_cycle_count = Some(remaining_cycles_after_completion);
    }

    pub(crate) fn record_propagated_master_transfer_start(&mut self) {
        self.propagated_master_transfer_start = true;
    }
}
