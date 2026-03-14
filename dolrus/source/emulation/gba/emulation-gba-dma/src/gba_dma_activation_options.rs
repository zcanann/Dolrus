use crate::{GbaDmaAddressControl, GbaDmaTransferWidth};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaDmaActivationOptions {
    destination_address_control_override: Option<GbaDmaAddressControl>,
    transfer_unit_count_override: Option<u32>,
    transfer_width_override: Option<GbaDmaTransferWidth>,
}

impl GbaDmaActivationOptions {
    pub const fn new() -> Self {
        Self {
            destination_address_control_override: None,
            transfer_unit_count_override: None,
            transfer_width_override: None,
        }
    }

    pub const fn with_destination_address_control_override(
        mut self,
        destination_address_control: GbaDmaAddressControl,
    ) -> Self {
        self.destination_address_control_override = Some(destination_address_control);
        self
    }

    pub const fn with_transfer_unit_count_override(
        mut self,
        transfer_unit_count: u32,
    ) -> Self {
        self.transfer_unit_count_override = Some(transfer_unit_count);
        self
    }

    pub const fn with_transfer_width_override(
        mut self,
        transfer_width: GbaDmaTransferWidth,
    ) -> Self {
        self.transfer_width_override = Some(transfer_width);
        self
    }

    pub(crate) const fn destination_address_control_override(self) -> Option<GbaDmaAddressControl> {
        self.destination_address_control_override
    }

    pub(crate) const fn transfer_unit_count_override(self) -> Option<u32> {
        self.transfer_unit_count_override
    }

    pub(crate) const fn transfer_width_override(self) -> Option<GbaDmaTransferWidth> {
        self.transfer_width_override
    }
}
