#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GameCubeMachineApploaderEntryFunctionTable {
    init_function_address: u32,
    main_function_address: u32,
    close_function_address: u32,
}

impl GameCubeMachineApploaderEntryFunctionTable {
    pub(crate) const fn new(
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

    pub(crate) const fn init_function_address(self) -> u32 {
        self.init_function_address
    }

    pub(crate) const fn main_function_address(self) -> u32 {
        self.main_function_address
    }

    pub(crate) const fn close_function_address(self) -> u32 {
        self.close_function_address
    }
}

#[cfg(test)]
mod tests {
    use super::GameCubeMachineApploaderEntryFunctionTable;

    #[test]
    fn reports_each_apploader_entry_callback_address() {
        let function_table = GameCubeMachineApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0x8123_3000);

        assert_eq!(function_table.init_function_address(), 0x8123_1000);
        assert_eq!(function_table.main_function_address(), 0x8123_2000);
        assert_eq!(function_table.close_function_address(), 0x8123_3000);
    }
}
