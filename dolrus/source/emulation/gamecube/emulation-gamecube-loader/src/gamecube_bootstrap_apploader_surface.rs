use emulation_common_loader::GcWiiApploaderBootstrapSurface;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameCubeBootstrapApploaderSurface {
    entry_function_table_address: u32,
    report_stub_address: u32,
    report_stub_word_value: u32,
    transfer_target_pointer_address: u32,
    transfer_length_pointer_address: u32,
    transfer_disc_offset_pointer_address: u32,
}

impl GameCubeBootstrapApploaderSurface {
    pub const fn new() -> Self {
        Self {
            entry_function_table_address: 0x8000_3100,
            report_stub_address: 0x8130_0000,
            report_stub_word_value: 0x4E80_0020,
            transfer_target_pointer_address: 0x8130_0004,
            transfer_length_pointer_address: 0x8130_0008,
            transfer_disc_offset_pointer_address: 0x8130_000C,
        }
    }

    pub const fn init_function_pointer_address(&self) -> u32 {
        self.entry_function_table_address
    }

    pub const fn main_function_pointer_address(&self) -> u32 {
        self.entry_function_table_address + 4
    }

    pub const fn close_function_pointer_address(&self) -> u32 {
        self.entry_function_table_address + 8
    }

    pub const fn report_stub_address(&self) -> u32 {
        self.report_stub_address
    }

    pub const fn report_stub_word_value(&self) -> u32 {
        self.report_stub_word_value
    }

    pub const fn transfer_target_pointer_address(&self) -> u32 {
        self.transfer_target_pointer_address
    }

    pub const fn transfer_length_pointer_address(&self) -> u32 {
        self.transfer_length_pointer_address
    }

    pub const fn transfer_disc_offset_pointer_address(&self) -> u32 {
        self.transfer_disc_offset_pointer_address
    }
}

impl Default for GameCubeBootstrapApploaderSurface {
    fn default() -> Self {
        Self::new()
    }
}

impl GcWiiApploaderBootstrapSurface for GameCubeBootstrapApploaderSurface {
    fn init_function_pointer_address(&self) -> u32 {
        self.entry_function_table_address
    }

    fn main_function_pointer_address(&self) -> u32 {
        self.entry_function_table_address + 4
    }

    fn close_function_pointer_address(&self) -> u32 {
        self.entry_function_table_address + 8
    }

    fn report_stub_address(&self) -> u32 {
        self.report_stub_address
    }

    fn report_stub_word_value(&self) -> u32 {
        self.report_stub_word_value
    }

    fn transfer_target_pointer_address(&self) -> u32 {
        self.transfer_target_pointer_address
    }

    fn transfer_length_pointer_address(&self) -> u32 {
        self.transfer_length_pointer_address
    }

    fn transfer_disc_offset_pointer_address(&self) -> u32 {
        self.transfer_disc_offset_pointer_address
    }
}

#[cfg(test)]
mod tests {
    use super::GameCubeBootstrapApploaderSurface;

    #[test]
    fn exposes_dolphin_compatible_apploader_callback_addresses() {
        let surface = GameCubeBootstrapApploaderSurface::new();

        assert_eq!(surface.init_function_pointer_address(), 0x8000_3100);
        assert_eq!(surface.main_function_pointer_address(), 0x8000_3104);
        assert_eq!(surface.close_function_pointer_address(), 0x8000_3108);
        assert_eq!(surface.report_stub_address(), 0x8130_0000);
        assert_eq!(surface.report_stub_word_value(), 0x4E80_0020);
        assert_eq!(surface.transfer_target_pointer_address(), 0x8130_0004);
        assert_eq!(surface.transfer_length_pointer_address(), 0x8130_0008);
        assert_eq!(surface.transfer_disc_offset_pointer_address(), 0x8130_000C);
    }
}
