#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaAudioPsgMixControl {
    raw_value: u16,
}

impl GbaAudioPsgMixControl {
    pub(crate) const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub(crate) const fn sound1_left_enabled(self) -> bool {
        ((self.raw_value >> 12) & 0x01) != 0
    }

    pub(crate) const fn sound1_right_enabled(self) -> bool {
        ((self.raw_value >> 8) & 0x01) != 0
    }

    pub(crate) const fn sound2_left_enabled(self) -> bool {
        ((self.raw_value >> 13) & 0x01) != 0
    }

    pub(crate) const fn sound2_right_enabled(self) -> bool {
        ((self.raw_value >> 9) & 0x01) != 0
    }

    pub(crate) const fn sound3_left_enabled(self) -> bool {
        ((self.raw_value >> 14) & 0x01) != 0
    }

    pub(crate) const fn sound3_right_enabled(self) -> bool {
        ((self.raw_value >> 10) & 0x01) != 0
    }

    pub(crate) const fn sound4_left_enabled(self) -> bool {
        ((self.raw_value >> 15) & 0x01) != 0
    }

    pub(crate) const fn sound4_right_enabled(self) -> bool {
        ((self.raw_value >> 11) & 0x01) != 0
    }

    pub(crate) const fn left_master_volume(self) -> u8 {
        ((self.raw_value >> 4) & 0x07) as u8
    }

    pub(crate) const fn right_master_volume(self) -> u8 {
        (self.raw_value & 0x07) as u8
    }
}
