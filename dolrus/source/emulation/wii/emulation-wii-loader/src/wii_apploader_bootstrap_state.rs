use common_errors::DolrusError;

use crate::{WiiApploaderEntryFunctionTable, WiiApploaderTransferRequest, WiiBootstrapApploaderSurface};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiApploaderBootstrapState {
    init_function_address: u32,
    main_function_address: u32,
    close_function_address: u32,
    transfer_target_address: u32,
    transfer_byte_count: u32,
    transfer_disc_offset_word_units: u32,
}

impl WiiApploaderBootstrapState {
    pub const fn new(
        init_function_address: u32,
        main_function_address: u32,
        close_function_address: u32,
        transfer_target_address: u32,
        transfer_byte_count: u32,
        transfer_disc_offset_word_units: u32,
    ) -> Self {
        Self {
            init_function_address,
            main_function_address,
            close_function_address,
            transfer_target_address,
            transfer_byte_count,
            transfer_disc_offset_word_units,
        }
    }

    pub fn from_bootstrap_surface_values(
        report_stub_word_value: u32,
        function_table: WiiApploaderEntryFunctionTable,
        transfer_request: WiiApploaderTransferRequest,
    ) -> Result<Self, DolrusError> {
        let apploader_bootstrap_surface = WiiBootstrapApploaderSurface::new();
        if report_stub_word_value != apploader_bootstrap_surface.report_stub_word_value() {
            return Err(DolrusError::new(format!(
                "wii machine apploader report stub word at 0x{:08X} has 0x{report_stub_word_value:08X} instead of 0x{:08X}",
                apploader_bootstrap_surface.report_stub_address(),
                apploader_bootstrap_surface.report_stub_word_value()
            )));
        }

        Ok(Self::new(
            function_table.init_function_address(),
            function_table.main_function_address(),
            function_table.close_function_address(),
            transfer_request.target_address(),
            transfer_request.byte_count(),
            transfer_request.disc_offset_word_units(),
        ))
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

    pub const fn transfer_target_address(self) -> u32 {
        self.transfer_target_address
    }

    pub const fn transfer_byte_count(self) -> u32 {
        self.transfer_byte_count
    }

    pub const fn transfer_disc_offset_word_units(self) -> u32 {
        self.transfer_disc_offset_word_units
    }

    pub const fn transfer_disc_offset_bytes(self) -> u64 {
        (self.transfer_disc_offset_word_units as u64) << 2
    }
}

#[cfg(test)]
mod tests {
    use super::WiiApploaderBootstrapState;
    use crate::{WiiApploaderEntryFunctionTable, WiiApploaderTransferRequest};

    #[test]
    fn reconstructs_a_typed_apploader_bootstrap_state_from_surface_values() {
        let bootstrap_state = WiiApploaderBootstrapState::from_bootstrap_surface_values(
            0x4E80_0020,
            WiiApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0098, 0x8120_00A0),
            WiiApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00),
        )
        .unwrap();

        assert_eq!(
            bootstrap_state,
            WiiApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0x8000_3100, 0x30, 0x0C00)
        );
        assert_eq!(bootstrap_state.transfer_disc_offset_bytes(), 0x3000);
    }

    #[test]
    fn rejects_report_stub_drift() {
        let bootstrap_error = WiiApploaderBootstrapState::from_bootstrap_surface_values(
            0x6000_0000,
            WiiApploaderEntryFunctionTable::new(0, 0, 0),
            WiiApploaderTransferRequest::new(0, 0, 0),
        )
        .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "wii machine apploader report stub word at 0x81300000 has 0x60000000 instead of 0x4E800020"
        );
    }
}
