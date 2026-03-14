use crate::{GbaDmaAddressControl, GbaDmaChannelId, GbaDmaTransferTiming, GbaDmaTransferWidth};

const GBA_DMA_ENABLE_BIT_MASK: u16 = 0x8000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaDmaControl {
    raw_value: u16,
}

impl GbaDmaControl {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn destination_address_control(self) -> GbaDmaAddressControl {
        GbaDmaAddressControl::from_bits(((self.raw_value >> 5) & 0x03) as u8)
    }

    pub const fn enabled(self) -> bool {
        (self.raw_value & GBA_DMA_ENABLE_BIT_MASK) != 0
    }

    pub const fn game_pak_drq_enabled(self) -> bool {
        ((self.raw_value >> 11) & 0x01) != 0
    }

    pub const fn irq_enabled(self) -> bool {
        ((self.raw_value >> 14) & 0x01) != 0
    }

    pub const fn masked_for_channel(
        self,
        channel_id: GbaDmaChannelId,
    ) -> Self {
        Self::new(self.raw_value & channel_id.control_register_mask())
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn repeat_enabled(self) -> bool {
        ((self.raw_value >> 9) & 0x01) != 0
    }

    pub const fn source_address_control(self) -> GbaDmaAddressControl {
        GbaDmaAddressControl::from_bits(((self.raw_value >> 7) & 0x03) as u8)
    }

    pub const fn timing(self) -> GbaDmaTransferTiming {
        GbaDmaTransferTiming::from_bits(((self.raw_value >> 12) & 0x03) as u8)
    }

    pub const fn transfer_width(self) -> GbaDmaTransferWidth {
        GbaDmaTransferWidth::from_control_bit(((self.raw_value >> 10) & 0x01) != 0)
    }

    pub const fn with_enable_cleared(self) -> Self {
        Self::new(self.raw_value & !GBA_DMA_ENABLE_BIT_MASK)
    }
}
