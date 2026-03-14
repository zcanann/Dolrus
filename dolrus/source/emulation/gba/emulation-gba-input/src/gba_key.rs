pub const GBA_KEY_COUNT: usize = 10;
pub const GBA_KEY_MASK: u16 = (1u16 << GBA_KEY_COUNT) - 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaKey {
    A,
    B,
    Select,
    Start,
    Right,
    Left,
    Up,
    Down,
    R,
    L,
}

impl GbaKey {
    pub const fn bit_index(self) -> u8 {
        match self {
            Self::A => 0,
            Self::B => 1,
            Self::Select => 2,
            Self::Start => 3,
            Self::Right => 4,
            Self::Left => 5,
            Self::Up => 6,
            Self::Down => 7,
            Self::R => 8,
            Self::L => 9,
        }
    }

    pub const fn bit_mask(self) -> u16 {
        1u16 << self.bit_index()
    }
}
