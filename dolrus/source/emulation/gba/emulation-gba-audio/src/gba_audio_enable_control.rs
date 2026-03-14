#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaAudioEnableControl {
    raw_value: u16,
}

impl GbaAudioEnableControl {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn active_psg_channel_mask(self) -> u8 {
        (self.raw_value & 0x000F) as u8
    }

    pub const fn master_enabled(self) -> bool {
        (self.raw_value & 0x0080) != 0
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }
}

impl From<u16> for GbaAudioEnableControl {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}
