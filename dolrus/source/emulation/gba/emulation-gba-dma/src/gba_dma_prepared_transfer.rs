use crate::{GbaDmaAddressControl, GbaDmaChannelId, GbaDmaControl, GbaDmaTransferWidth};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaDmaPreparedTransfer {
    channel_id: GbaDmaChannelId,
    control: GbaDmaControl,
    destination_address: u32,
    destination_address_control: GbaDmaAddressControl,
    remaining_transfer_unit_count: u32,
    source_address: u32,
    transferred_value: u32,
    transfer_width: GbaDmaTransferWidth,
}

impl GbaDmaPreparedTransfer {
    pub(crate) const fn new(
        channel_id: GbaDmaChannelId,
        control: GbaDmaControl,
        source_address: u32,
        destination_address: u32,
        destination_address_control: GbaDmaAddressControl,
        transfer_width: GbaDmaTransferWidth,
        transferred_value: u32,
        remaining_transfer_unit_count: u32,
    ) -> Self {
        Self {
            channel_id,
            control,
            destination_address,
            destination_address_control,
            remaining_transfer_unit_count,
            source_address,
            transferred_value,
            transfer_width,
        }
    }

    pub const fn channel_id(&self) -> GbaDmaChannelId {
        self.channel_id
    }

    pub(crate) const fn control(&self) -> GbaDmaControl {
        self.control
    }

    pub const fn destination_address(&self) -> u32 {
        self.destination_address
    }

    pub(crate) const fn destination_address_control(&self) -> GbaDmaAddressControl {
        self.destination_address_control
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

    pub const fn transfer_width(&self) -> GbaDmaTransferWidth {
        self.transfer_width
    }
}
