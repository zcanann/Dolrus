#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameCubeApploaderEntryFunctionTable {
    init_function_address: u32,
    main_function_address: u32,
    close_function_address: u32,
}

impl GameCubeApploaderEntryFunctionTable {
    pub const fn from_surface_word_values(
        init_function_address: u32,
        main_function_address: u32,
        close_function_address: u32,
    ) -> Self {
        Self::new(init_function_address, main_function_address, close_function_address)
    }

    pub const fn new(
        init_function_address: u32,
        main_function_address: u32,
        close_function_address: u32,
    ) -> Self {
        Self {
            init_function_address,
            main_function_address,
            close_function_address,
        }
    }

    pub const fn init_function_address(self) -> u32 {
        self.init_function_address
    }

    pub const fn main_function_address(self) -> u32 {
        self.main_function_address
    }

    pub const fn close_function_address(self) -> u32 {
        self.close_function_address
    }
}

#[cfg(test)]
mod tests {
    use super::GameCubeApploaderEntryFunctionTable;

    #[test]
    fn reports_each_apploader_entry_callback_address() {
        let function_table = GameCubeApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0x8123_3000);

        assert_eq!(function_table.init_function_address(), 0x8123_1000);
        assert_eq!(function_table.main_function_address(), 0x8123_2000);
        assert_eq!(function_table.close_function_address(), 0x8123_3000);
    }

    #[test]
    fn reconstructs_the_entry_function_table_from_staged_surface_words() {
        let function_table = GameCubeApploaderEntryFunctionTable::from_surface_word_values(0x8123_1000, 0x8123_2000, 0x8123_3000);

        assert_eq!(function_table, GameCubeApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0x8123_3000));
    }
}
