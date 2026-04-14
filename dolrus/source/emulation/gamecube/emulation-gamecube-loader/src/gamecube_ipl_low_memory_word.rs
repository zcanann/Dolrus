use common_errors::DolrusError;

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

    pub fn validate_matches_retained_state(
        self,
        retained_word: Self,
    ) -> Result<Self, DolrusError> {
        if self.word_value() != retained_word.word_value() {
            let label = describe_ipl_low_memory_word(self.main_ram_address());
            return Err(DolrusError::new(format!(
                "gamecube machine retained IPL {label} word at 0x{:08X} has 0x{:08X} instead of 0x{:08X}",
                self.main_ram_address(),
                self.word_value(),
                retained_word.word_value(),
            )));
        }

        Ok(self)
    }
}

fn describe_ipl_low_memory_word(address: u32) -> &'static str {
    match address {
        0x8000_0020 => "booted-from-bootrom magic",
        0x8000_0028 => "main RAM size",
        0x8000_002C => "console type",
        0x8000_00CC => "TV mode",
        0x8000_00D0 => "ARAM size",
        0x8000_00F0 => "simulated main RAM size",
        0x8000_00F4 => "BI2 location",
        0x8000_00F8 => "bus clock",
        0x8000_00FC => "cpu clock",
        0x8000_0300 => "DSI handler",
        0x8000_0800 => "FPU handler",
        0x8000_0C00 => "syscall handler",
        _ => "low-memory",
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

    #[test]
    fn rejects_retained_low_memory_word_drift() {
        let validation_error = GameCubeIplLowMemoryWord::new(0x8000_00F4, 0x817F_DF00)
            .validate_matches_retained_state(GameCubeIplLowMemoryWord::new(0x8000_00F4, 0x817F_DF80))
            .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gamecube machine retained IPL BI2 location word at 0x800000F4 has 0x817FDF00 instead of 0x817FDF80"
        );
    }
}
