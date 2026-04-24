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

    pub fn accumulate_with_elapsed_cycles(
        &mut self,
        other: Self,
        active_cycle_count_before_chunk: u32,
        chunk_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        if !self.transfer_ready_to_finish() {
            if let Some(remaining_active_cycle_count_after_transfer_ready) = other.transfer_ready_post_event_cycle_count() {
                self.record_elapsed_transfer_ready_cycle_count(elapsed_active_cycle_count_through_event(
                    active_cycle_count_before_chunk,
                    chunk_active_cycle_count,
                    remaining_active_cycle_count_after_transfer_ready,
                    "GBA serial elapsed transfer-ready cycle count overflowed",
                )?);
            }
        }
        self.advanced_transfer |= other.advanced_transfer;

        Ok(())
    }

    pub fn record_elapsed_transfer_ready_cycle_count(
        &mut self,
        elapsed_active_cycle_count: u32,
    ) {
        if !self.transfer_ready_to_finish() {
            self.transfer_ready_post_event_cycle_count
                .set(elapsed_active_cycle_count);
        }
    }

    pub fn finalize_elapsed_transfer_ready_cycle_count(
        &mut self,
        total_active_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        let Some(elapsed_active_cycle_count) = self.transfer_ready_post_event_cycle_count() else {
            return Ok(());
        };
        self.transfer_ready_post_event_cycle_count.set(
            total_active_cycle_count
                .checked_sub(elapsed_active_cycle_count)
                .ok_or_else(|| DolrusError::new("GBA serial elapsed transfer-ready cycle count exceeded total active cycle count"))?,
        );
        Ok(())
    }
}

fn elapsed_active_cycle_count_through_event(
    active_cycle_count_before_chunk: u32,
    chunk_active_cycle_count: u32,
    remaining_active_cycle_count_after_event: u32,
    overflow_message: &str,
) -> Result<u32, DolrusError> {
    let elapsed_active_cycle_count_within_chunk = chunk_active_cycle_count
        .checked_sub(remaining_active_cycle_count_after_event)
        .ok_or_else(|| DolrusError::new("GBA serial event cycle count underflowed within a runtime chunk"))?;
    active_cycle_count_before_chunk
        .checked_add(elapsed_active_cycle_count_within_chunk)
        .ok_or_else(|| DolrusError::new(overflow_message))
}
