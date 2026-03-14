#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaInterruptKind {
    VBlank,
    HBlank,
    VCounter,
    Timer0,
    Timer1,
    Timer2,
    Timer3,
    Serial,
    Dma0,
    Dma1,
    Dma2,
    Dma3,
    Keypad,
    GamePak,
}

impl GbaInterruptKind {
    pub const fn bit_index(self) -> u8 {
        match self {
            Self::VBlank => 0,
            Self::HBlank => 1,
            Self::VCounter => 2,
            Self::Timer0 => 3,
            Self::Timer1 => 4,
            Self::Timer2 => 5,
            Self::Timer3 => 6,
            Self::Serial => 7,
            Self::Dma0 => 8,
            Self::Dma1 => 9,
            Self::Dma2 => 10,
            Self::Dma3 => 11,
            Self::Keypad => 12,
            Self::GamePak => 13,
        }
    }

    pub const fn bit_mask(self) -> u16 {
        1u16 << self.bit_index()
    }
}

#[cfg(test)]
mod tests {
    use super::GbaInterruptKind;

    #[test]
    fn maps_interrupts_to_the_gba_ie_and_if_bit_positions() {
        assert_eq!(GbaInterruptKind::VBlank.bit_index(), 0);
        assert_eq!(GbaInterruptKind::VBlank.bit_mask(), 0x0001);
        assert_eq!(GbaInterruptKind::Timer3.bit_index(), 6);
        assert_eq!(GbaInterruptKind::Serial.bit_mask(), 0x0080);
        assert_eq!(GbaInterruptKind::Keypad.bit_mask(), 0x1000);
        assert_eq!(GbaInterruptKind::GamePak.bit_mask(), 0x2000);
    }
}
