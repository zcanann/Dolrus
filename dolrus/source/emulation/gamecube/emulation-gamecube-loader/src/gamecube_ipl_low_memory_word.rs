#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameCubeIplLowMemoryWord {
    main_ram_address: u32,
    word_value: u32,
}

impl GameCubeIplLowMemoryWord {
    pub const fn new(
        main_ram_address: u32,
        word_value: u32,
    ) -> Self {
        Self { main_ram_address, word_value }
    }

    pub const fn main_ram_address(self) -> u32 {
        self.main_ram_address
    }

    pub const fn word_value(self) -> u32 {
        self.word_value
    }
}

#[cfg(test)]
mod tests {
    use super::GameCubeIplLowMemoryWord;

    #[test]
    fn reports_the_address_and_word_value() {
        let low_memory_word = GameCubeIplLowMemoryWord::new(0x8000_0020, 0x0D15_EA5E);

        assert_eq!(low_memory_word.main_ram_address(), 0x8000_0020);
        assert_eq!(low_memory_word.word_value(), 0x0D15_EA5E);
    }
}
