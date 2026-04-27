use crate::{GbaDmaChannelId, GbaDmaTransferTiming, GbaDmaTransferWidth};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaDmaTransferStepOutcome {
    channel_id: GbaDmaChannelId,
    source_address: u32,
    destination_address: u32,
    transferred_value: u32,
    transfer_timing: GbaDmaTransferTiming,
    transfer_width: GbaDmaTransferWidth,
    remaining_transfer_unit_count: u32,
    completed_channel_transfer: bool,
}

impl GbaDmaTransferStepOutcome {
    pub(crate) fn new(
        channel_id: GbaDmaChannelId,
        source_address: u32,
        destination_address: u32,
        transferred_value: u32,
        transfer_timing: GbaDmaTransferTiming,
        transfer_width: GbaDmaTransferWidth,
        remaining_transfer_unit_count: u32,
        completed_channel_transfer: bool,
    ) -> Self {
        Self {
            channel_id,
            source_address,
            destination_address,
            transferred_value,
            transfer_timing,
            transfer_width,
            remaining_transfer_unit_count,
            completed_channel_transfer,
        }
    }

    pub const fn channel_id(&self) -> GbaDmaChannelId {
        self.channel_id
    }

    pub const fn completed_channel_transfer(&self) -> bool {
        self.completed_channel_transfer
    }

    pub const fn destination_address(&self) -> u32 {
        self.destination_address
    }

    pub const fn remaining_transfer_unit_count(&self) -> u32 {
        self.remaining_transfer_unit_count
    }

    pub const fn source_address(&self) -> u32 {
        self.source_address
    }

    pub const fn transferred_value(&self) -> u32 {
        self.transferred_value
    }

    pub const fn transfer_timing(&self) -> GbaDmaTransferTiming {
        self.transfer_timing
    }

    pub const fn transfer_width(&self) -> GbaDmaTransferWidth {
        self.transfer_width
    }
}
