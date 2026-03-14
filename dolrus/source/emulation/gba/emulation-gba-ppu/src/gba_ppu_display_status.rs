const GBA_PPU_DISPLAY_STATUS_HBLANK_BIT_MASK: u16 = 0x0002;
const GBA_PPU_DISPLAY_STATUS_VBLANK_BIT_MASK: u16 = 0x0001;
const GBA_PPU_DISPLAY_STATUS_VCOUNTER_BIT_MASK: u16 = 0x0004;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaPpuDisplayStatus {
    raw_value: u16,
}

impl GbaPpuDisplayStatus {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn hblank_irq_enabled(self) -> bool {
        ((self.raw_value >> 4) & 0x01) != 0
    }

    pub const fn in_hblank(self) -> bool {
        (self.raw_value & GBA_PPU_DISPLAY_STATUS_HBLANK_BIT_MASK) != 0
    }

    pub const fn in_vblank(self) -> bool {
        (self.raw_value & GBA_PPU_DISPLAY_STATUS_VBLANK_BIT_MASK) != 0
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn vblank_irq_enabled(self) -> bool {
        ((self.raw_value >> 3) & 0x01) != 0
    }

    pub const fn vcount_setting(self) -> u16 {
        self.raw_value >> 8
    }

    pub const fn vcounter_irq_enabled(self) -> bool {
        ((self.raw_value >> 5) & 0x01) != 0
    }

    pub const fn vcounter_matched(self) -> bool {
        (self.raw_value & GBA_PPU_DISPLAY_STATUS_VCOUNTER_BIT_MASK) != 0
    }

    pub const fn with_in_hblank(
        self,
        in_hblank: bool,
    ) -> Self {
        Self::new(update_flag(self.raw_value, GBA_PPU_DISPLAY_STATUS_HBLANK_BIT_MASK, in_hblank))
    }

    pub const fn with_in_vblank(
        self,
        in_vblank: bool,
    ) -> Self {
        Self::new(update_flag(self.raw_value, GBA_PPU_DISPLAY_STATUS_VBLANK_BIT_MASK, in_vblank))
    }

    pub const fn with_vcounter_matched(
        self,
        vcounter_matched: bool,
    ) -> Self {
        Self::new(update_flag(self.raw_value, GBA_PPU_DISPLAY_STATUS_VCOUNTER_BIT_MASK, vcounter_matched))
    }
}

const fn update_flag(
    raw_value: u16,
    bit_mask: u16,
    flag_enabled: bool,
) -> u16 {
    if flag_enabled { raw_value | bit_mask } else { raw_value & !bit_mask }
}
