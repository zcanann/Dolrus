#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaSerialStepOutcome {
    advanced_transfer: bool,
    transfer_ready_to_finish: bool,
}

impl GbaSerialStepOutcome {
    pub const fn advanced_transfer(&self) -> bool {
        self.advanced_transfer
    }

    pub const fn transfer_ready_to_finish(&self) -> bool {
        self.transfer_ready_to_finish
    }

    pub(crate) fn record_advanced_transfer(&mut self) {
        self.advanced_transfer = true;
    }

    pub(crate) fn record_transfer_ready_to_finish(&mut self) {
        self.transfer_ready_to_finish = true;
    }
}
