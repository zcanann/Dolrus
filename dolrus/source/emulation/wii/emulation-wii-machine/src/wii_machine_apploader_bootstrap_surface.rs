#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiMachineApploaderBootstrapSurface {
    entry_function_table_address: u32,
    report_stub_address: u32,
    transfer_target_pointer_address: u32,
    transfer_length_pointer_address: u32,
    transfer_disc_offset_pointer_address: u32,
}

impl WiiMachineApploaderBootstrapSurface {
    pub const fn new() -> Self {
        Self {
            entry_function_table_address: 0x8000_4000,
            report_stub_address: 0x8130_0000,
            transfer_target_pointer_address: 0x8130_0004,
            transfer_length_pointer_address: 0x8130_0008,
            transfer_disc_offset_pointer_address: 0x8130_000C,
        }
    }

    pub const fn entry_function_table_address(&self) -> u32 {
        self.entry_function_table_address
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

impl Default for WiiMachineApploaderBootstrapSurface {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::WiiMachineApploaderBootstrapSurface;

    #[test]
    fn exposes_dolphin_compatible_apploader_callback_addresses() {
        let surface = WiiMachineApploaderBootstrapSurface::new();

        assert_eq!(surface.entry_function_table_address(), 0x8000_4000);
        assert_eq!(surface.init_function_pointer_address(), 0x8000_4000);
        assert_eq!(surface.main_function_pointer_address(), 0x8000_4004);
        assert_eq!(surface.close_function_pointer_address(), 0x8000_4008);
        assert_eq!(surface.report_stub_address(), 0x8130_0000);
        assert_eq!(surface.transfer_target_pointer_address(), 0x8130_0004);
        assert_eq!(surface.transfer_length_pointer_address(), 0x8130_0008);
        assert_eq!(surface.transfer_disc_offset_pointer_address(), 0x8130_000C);
    }
}
