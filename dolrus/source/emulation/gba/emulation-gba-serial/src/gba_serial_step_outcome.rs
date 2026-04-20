use common_errors::DolrusError;
use common_types::ZeroIsNoneU32;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaSerialStepOutcome {
    advanced_transfer: bool,
    transfer_ready_post_event_cycle_count: ZeroIsNoneU32,
}

impl GbaSerialStepOutcome {
    pub const fn advanced_transfer(&self) -> bool {
        self.advanced_transfer
    }

    pub const fn transfer_ready_to_finish(&self) -> bool {
        self.transfer_ready_post_event_cycle_count.is_some()
    }

    pub const fn transfer_ready_post_event_cycle_count(&self) -> Option<u32> {
        self.transfer_ready_post_event_cycle_count.get()
    }

    pub(crate) fn record_advanced_transfer(&mut self) {
        self.advanced_transfer = true;
    }

    pub fn record_transfer_ready_to_finish(
        &mut self,
        remaining_cycles_after_transfer_ready: u32,
    ) {
        self.transfer_ready_post_event_cycle_count
            .set(remaining_cycles_after_transfer_ready);
    }

    pub fn accumulate_with_trailing_cycles(
        &mut self,
        other: Self,
        trailing_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        if !self.transfer_ready_to_finish() {
            if let Some(transfer_ready_post_event_cycle_count) = other.transfer_ready_post_event_cycle_count() {
                self.transfer_ready_post_event_cycle_count.set(
                    transfer_ready_post_event_cycle_count
                        .checked_add(trailing_active_cycle_count)
                        .ok_or_else(|| DolrusError::new("GBA serial transfer-ready cycle count accumulation overflowed"))?,
                );
            }
        }
        self.advanced_transfer |= other.advanced_transfer;

        Ok(())
    }
}
