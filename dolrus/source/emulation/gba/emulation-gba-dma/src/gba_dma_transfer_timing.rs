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
}
