use emulation_gba_serial::GbaSerialMode;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaNormalLinkStepOutcome {
    completed_transfer: bool,
    completed_transfer_mode: Option<GbaSerialMode>,
    propagated_primary_transfer_start: bool,
}

impl GbaNormalLinkStepOutcome {
    pub const fn completed_transfer(&self) -> bool {
        self.completed_transfer
    }

    pub const fn completed_transfer_mode(&self) -> Option<GbaSerialMode> {
        self.completed_transfer_mode
    }

    pub const fn propagated_primary_transfer_start(&self) -> bool {
        self.propagated_primary_transfer_start
    }

    pub(crate) fn record_completed_transfer(
        &mut self,
        transfer_mode: GbaSerialMode,
    ) {
        self.completed_transfer = true;
        self.completed_transfer_mode = Some(transfer_mode);
    }

    pub(crate) fn record_propagated_primary_transfer_start(&mut self) {
        self.propagated_primary_transfer_start = true;
    }
}
