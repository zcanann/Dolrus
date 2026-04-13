#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GameCubeMachineApploaderBootstrapSurface {
    entry_function_table_address: u32,
    report_stub_address: u32,
    transfer_target_pointer_address: u32,
    transfer_length_pointer_address: u32,
    transfer_disc_offset_pointer_address: u32,
}

impl GameCubeMachineApploaderBootstrapSurface {
    pub(crate) const fn new() -> Self {
        Self {
            entry_function_table_address: 0x8000_3100,
            report_stub_address: 0x8130_0000,
            transfer_target_pointer_address: 0x8130_0004,
            transfer_length_pointer_address: 0x8130_0008,
            transfer_disc_offset_pointer_address: 0x8130_000C,
        }
    }

    pub(crate) const fn init_function_pointer_address(&self) -> u32 {
        self.entry_function_table_address
    }

    pub(crate) const fn main_function_pointer_address(&self) -> u32 {
        self.entry_function_table_address + 4
    }

    pub(crate) const fn close_function_pointer_address(&self) -> u32 {
        self.entry_function_table_address + 8
    }

    pub(crate) const fn report_stub_address(&self) -> u32 {
        self.report_stub_address
    }

    pub(crate) const fn transfer_target_pointer_address(&self) -> u32 {
        self.transfer_target_pointer_address
    }

    pub(crate) const fn transfer_length_pointer_address(&self) -> u32 {
        self.transfer_length_pointer_address
    }

    pub(crate) const fn transfer_disc_offset_pointer_address(&self) -> u32 {
        self.transfer_disc_offset_pointer_address
    }
}

impl Default for GameCubeMachineApploaderBootstrapSurface {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::GameCubeMachineApploaderBootstrapSurface;

    #[test]
    fn exposes_dolphin_compatible_apploader_callback_addresses() {
        let surface = GameCubeMachineApploaderBootstrapSurface::new();

        assert_eq!(surface.init_function_pointer_address(), 0x8000_3100);
        assert_eq!(surface.main_function_pointer_address(), 0x8000_3104);
        assert_eq!(surface.close_function_pointer_address(), 0x8000_3108);
        assert_eq!(surface.report_stub_address(), 0x8130_0000);
        assert_eq!(surface.transfer_target_pointer_address(), 0x8130_0004);
        assert_eq!(surface.transfer_length_pointer_address(), 0x8130_0008);
        assert_eq!(surface.transfer_disc_offset_pointer_address(), 0x8130_000C);
    }
}
