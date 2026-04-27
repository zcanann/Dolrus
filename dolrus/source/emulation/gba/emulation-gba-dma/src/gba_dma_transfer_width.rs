use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaDmaTransferWidth {
    Halfword,
    Word,
}

impl GbaDmaTransferWidth {
    pub const fn from_control_bit(width_bit_is_set: bool) -> Self {
        if width_bit_is_set { Self::Word } else { Self::Halfword }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Halfword => 0,
            Self::Word => 1,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Halfword => "halfword",
            Self::Word => "word",
        }
    }

    pub const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        match self {
            Self::Halfword => Arm7tdmiMemoryAccessWidth::Halfword,
            Self::Word => Arm7tdmiMemoryAccessWidth::Word,
        }
    }

    pub const fn align_address(
        self,
        address: u32,
    ) -> u32 {
        self.access_width().aligned_address(address)
    }

    pub const fn byte_count(self) -> u32 {
        self.access_width().byte_count()
    }
}
