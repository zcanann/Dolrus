#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaDmaTransferTiming {
    Immediate,
    VBlank,
    HBlank,
    Special,
}

impl GbaDmaTransferTiming {
    pub const fn from_bits(raw_bits: u8) -> Self {
        match raw_bits & 0x03 {
            0 => Self::Immediate,
            1 => Self::VBlank,
            2 => Self::HBlank,
            3 => Self::Special,
            _ => unreachable!(),
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Immediate => 0,
            Self::VBlank => 1,
            Self::HBlank => 2,
            Self::Special => 3,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Immediate => "immediate",
            Self::VBlank => "vblank",
            Self::HBlank => "hblank",
            Self::Special => "special",
        }
    }
}
