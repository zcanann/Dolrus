use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{
    GBA_IO_REGISTER_DMA0CNT_HI_OFFSET, GBA_IO_REGISTER_DMA0CNT_LO_OFFSET, GBA_IO_REGISTER_DMA0DAD_HI_OFFSET, GBA_IO_REGISTER_DMA0DAD_LO_OFFSET,
    GBA_IO_REGISTER_DMA0SAD_HI_OFFSET, GBA_IO_REGISTER_DMA0SAD_LO_OFFSET, GBA_IO_REGISTER_DMA1CNT_HI_OFFSET, GBA_IO_REGISTER_DMA1CNT_LO_OFFSET,
    GBA_IO_REGISTER_DMA1DAD_HI_OFFSET, GBA_IO_REGISTER_DMA1DAD_LO_OFFSET, GBA_IO_REGISTER_DMA1SAD_HI_OFFSET, GBA_IO_REGISTER_DMA1SAD_LO_OFFSET,
    GBA_IO_REGISTER_DMA2CNT_HI_OFFSET, GBA_IO_REGISTER_DMA2CNT_LO_OFFSET, GBA_IO_REGISTER_DMA2DAD_HI_OFFSET, GBA_IO_REGISTER_DMA2DAD_LO_OFFSET,
    GBA_IO_REGISTER_DMA2SAD_HI_OFFSET, GBA_IO_REGISTER_DMA2SAD_LO_OFFSET, GBA_IO_REGISTER_DMA3CNT_HI_OFFSET, GBA_IO_REGISTER_DMA3CNT_LO_OFFSET,
    GBA_IO_REGISTER_DMA3DAD_HI_OFFSET, GBA_IO_REGISTER_DMA3DAD_LO_OFFSET, GBA_IO_REGISTER_DMA3SAD_HI_OFFSET, GBA_IO_REGISTER_DMA3SAD_LO_OFFSET,
};

use crate::GbaDmaTransferTiming;

pub const GBA_DMA_CHANNEL_COUNT: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaDmaChannelId {
    Dma0,
    Dma1,
    Dma2,
    Dma3,
}

impl GbaDmaChannelId {
    pub const ALL: [Self; GBA_DMA_CHANNEL_COUNT] = [Self::Dma0, Self::Dma1, Self::Dma2, Self::Dma3];

    pub const fn bit_mask(self) -> u8 {
        1 << self.index()
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Dma0 => 0,
            Self::Dma1 => 1,
            Self::Dma2 => 2,
            Self::Dma3 => 3,
        }
    }

    pub const fn source_register_offsets(self) -> (u16, u16) {
        match self {
            Self::Dma0 => (GBA_IO_REGISTER_DMA0SAD_LO_OFFSET, GBA_IO_REGISTER_DMA0SAD_HI_OFFSET),
            Self::Dma1 => (GBA_IO_REGISTER_DMA1SAD_LO_OFFSET, GBA_IO_REGISTER_DMA1SAD_HI_OFFSET),
            Self::Dma2 => (GBA_IO_REGISTER_DMA2SAD_LO_OFFSET, GBA_IO_REGISTER_DMA2SAD_HI_OFFSET),
            Self::Dma3 => (GBA_IO_REGISTER_DMA3SAD_LO_OFFSET, GBA_IO_REGISTER_DMA3SAD_HI_OFFSET),
        }
    }

    pub const fn destination_register_offsets(self) -> (u16, u16) {
        match self {
            Self::Dma0 => (GBA_IO_REGISTER_DMA0DAD_LO_OFFSET, GBA_IO_REGISTER_DMA0DAD_HI_OFFSET),
            Self::Dma1 => (GBA_IO_REGISTER_DMA1DAD_LO_OFFSET, GBA_IO_REGISTER_DMA1DAD_HI_OFFSET),
            Self::Dma2 => (GBA_IO_REGISTER_DMA2DAD_LO_OFFSET, GBA_IO_REGISTER_DMA2DAD_HI_OFFSET),
            Self::Dma3 => (GBA_IO_REGISTER_DMA3DAD_LO_OFFSET, GBA_IO_REGISTER_DMA3DAD_HI_OFFSET),
        }
    }

    pub const fn transfer_unit_count_register_offset(self) -> u16 {
        match self {
            Self::Dma0 => GBA_IO_REGISTER_DMA0CNT_LO_OFFSET,
            Self::Dma1 => GBA_IO_REGISTER_DMA1CNT_LO_OFFSET,
            Self::Dma2 => GBA_IO_REGISTER_DMA2CNT_LO_OFFSET,
            Self::Dma3 => GBA_IO_REGISTER_DMA3CNT_LO_OFFSET,
        }
    }

    pub const fn control_register_offset(self) -> u16 {
        match self {
            Self::Dma0 => GBA_IO_REGISTER_DMA0CNT_HI_OFFSET,
            Self::Dma1 => GBA_IO_REGISTER_DMA1CNT_HI_OFFSET,
            Self::Dma2 => GBA_IO_REGISTER_DMA2CNT_HI_OFFSET,
            Self::Dma3 => GBA_IO_REGISTER_DMA3CNT_HI_OFFSET,
        }
    }

    pub const fn control_register_mask(self) -> u16 {
        match self {
            Self::Dma0 | Self::Dma1 | Self::Dma2 => 0xF7E0,
            Self::Dma3 => 0xFFE0,
        }
    }

    pub const fn default_transfer_unit_count(self) -> u32 {
        match self {
            Self::Dma0 | Self::Dma1 | Self::Dma2 => 0x4000,
            Self::Dma3 => 0x1_0000,
        }
    }

    pub const fn destination_address_mask(self) -> u32 {
        match self {
            Self::Dma0 | Self::Dma1 | Self::Dma2 => 0x07FF_FFFE,
            Self::Dma3 => 0x0FFF_FFFE,
        }
    }

    pub const fn interrupt_kind(self) -> GbaInterruptKind {
        match self {
            Self::Dma0 => GbaInterruptKind::Dma0,
            Self::Dma1 => GbaInterruptKind::Dma1,
            Self::Dma2 => GbaInterruptKind::Dma2,
            Self::Dma3 => GbaInterruptKind::Dma3,
        }
    }

    pub const fn source_address_mask(self) -> u32 {
        match self {
            Self::Dma0 => 0x07FF_FFFE,
            Self::Dma1 | Self::Dma2 | Self::Dma3 => 0x0FFF_FFFE,
        }
    }

    pub const fn supports_timing(
        self,
        timing: GbaDmaTransferTiming,
    ) -> bool {
        !matches!((self, timing), (Self::Dma0, GbaDmaTransferTiming::Special))
    }
}
