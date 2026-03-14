#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaAudioBiasControl {
    raw_value: u16,
}

impl GbaAudioBiasControl {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn bias_level(self) -> u16 {
        self.raw_value & 0x03FF
    }

    pub const fn frame_sample_count(self) -> u32 {
        2u32 << self.resolution()
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn resolution(self) -> u8 {
        ((self.raw_value >> 14) & 0x03) as u8
    }

    pub const fn sample_interval_cycle_count(self) -> u32 {
        0x200u32 >> self.resolution()
    }
}

impl From<u16> for GbaAudioBiasControl {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}
