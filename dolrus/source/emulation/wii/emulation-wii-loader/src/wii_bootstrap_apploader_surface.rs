use emulation_common_loader::GcWiiApploaderBootstrapSurface;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiBootstrapApploaderSurface {
    entry_function_table_address: u32,
    report_stub_address: u32,
    transfer_target_pointer_address: u32,
    transfer_length_pointer_address: u32,
    transfer_disc_offset_pointer_address: u32,
    report_stub_word_value: u32,
}

impl WiiBootstrapApploaderSurface {
    pub const fn new() -> Self {
        Self {
            entry_function_table_address: 0x8000_4000,
            report_stub_address: 0x8130_0000,
            transfer_target_pointer_address: 0x8130_0004,
            transfer_length_pointer_address: 0x8130_0008,
            transfer_disc_offset_pointer_address: 0x8130_000C,
            report_stub_word_value: 0x4E80_0020,
        }
    }

    pub const fn init_function_pointer_address(self) -> u32 {
        self.entry_function_table_address
    }

    pub const fn main_function_pointer_address(self) -> u32 {
        self.entry_function_table_address + 4
    }

    pub const fn close_function_pointer_address(self) -> u32 {
        self.entry_function_table_address + 8
    }

    pub const fn report_stub_address(self) -> u32 {
        self.report_stub_address
    }

    pub const fn transfer_target_pointer_address(self) -> u32 {
        self.transfer_target_pointer_address
    }

    pub const fn transfer_length_pointer_address(self) -> u32 {
        self.transfer_length_pointer_address
    }

    pub const fn transfer_disc_offset_pointer_address(self) -> u32 {
        self.transfer_disc_offset_pointer_address
    }

    pub const fn report_stub_word_value(self) -> u32 {
        self.report_stub_word_value
    }
}

impl Default for WiiBootstrapApploaderSurface {
    fn default() -> Self {
        Self::new()
    }
}

impl GcWiiApploaderBootstrapSurface for WiiBootstrapApploaderSurface {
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
    use super::WiiBootstrapApploaderSurface;

    #[test]
    fn exposes_dolphin_compatible_apploader_callback_and_report_surface_values() {
        let surface = WiiBootstrapApploaderSurface::new();

        assert_eq!(surface.init_function_pointer_address(), 0x8000_4000);
        assert_eq!(surface.main_function_pointer_address(), 0x8000_4004);
        assert_eq!(surface.close_function_pointer_address(), 0x8000_4008);
        assert_eq!(surface.report_stub_address(), 0x8130_0000);
        assert_eq!(surface.transfer_target_pointer_address(), 0x8130_0004);
        assert_eq!(surface.transfer_length_pointer_address(), 0x8130_0008);
        assert_eq!(surface.transfer_disc_offset_pointer_address(), 0x8130_000C);
        assert_eq!(surface.report_stub_word_value(), 0x4E80_0020);
    }
}
