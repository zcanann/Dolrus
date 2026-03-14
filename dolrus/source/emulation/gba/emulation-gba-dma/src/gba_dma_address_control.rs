#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaDmaAddressControl {
    Increment,
    Decrement,
    Fixed,
    IncrementReload,
}

impl GbaDmaAddressControl {
    pub const fn from_bits(raw_bits: u8) -> Self {
        match raw_bits & 0x03 {
            0 => Self::Increment,
            1 => Self::Decrement,
            2 => Self::Fixed,
            3 => Self::IncrementReload,
            _ => unreachable!(),
        }
    }

    pub const fn destination_step_multiplier(self) -> i32 {
        match self {
            Self::Increment | Self::IncrementReload => 1,
            Self::Decrement => -1,
            Self::Fixed => 0,
        }
    }

    pub const fn source_step_multiplier(self) -> i32 {
        match self {
            Self::Increment | Self::IncrementReload => 1,
            Self::Decrement => -1,
            Self::Fixed => 0,
        }
    }
}
