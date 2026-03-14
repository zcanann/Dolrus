#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMultiplayerLinkStepOutcome {
    completed_transfer: bool,
    propagated_master_transfer_start: bool,
}

impl GbaMultiplayerLinkStepOutcome {
    pub const fn completed_transfer(&self) -> bool {
        self.completed_transfer
    }

    pub const fn propagated_master_transfer_start(&self) -> bool {
        self.propagated_master_transfer_start
    }

    pub(crate) fn record_completed_transfer(&mut self) {
        self.completed_transfer = true;
    }

    pub(crate) fn record_propagated_master_transfer_start(&mut self) {
        self.propagated_master_transfer_start = true;
    }
}
