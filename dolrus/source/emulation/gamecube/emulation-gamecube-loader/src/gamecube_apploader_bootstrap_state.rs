use common_errors::DolrusError;
use emulation_common_loader::{
    GcWiiApploaderRequiredCallbackFunctions, validate_gc_wii_apploader_report_stub_word, validate_gc_wii_apploader_required_callback_functions,
};

use crate::{GameCubeApploaderEntryFunctionTable, GameCubeApploaderTransferRequest, GameCubeBootstrapApploaderSurface};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameCubeApploaderBootstrapState {
    init_function_address: u32,
    main_function_address: u32,
    close_function_address: u32,
    transfer_target_address: u32,
    transfer_byte_count: u32,
    transfer_disc_offset_word_units: u32,
}

impl GameCubeApploaderBootstrapState {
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
        function_table: GameCubeApploaderEntryFunctionTable,
        transfer_request: GameCubeApploaderTransferRequest,
    ) -> Result<Self, DolrusError> {
        let apploader_bootstrap_surface = GameCubeBootstrapApploaderSurface::new();
        validate_gc_wii_apploader_report_stub_word("gamecube machine", &apploader_bootstrap_surface, report_stub_word_value)?;

        Ok(Self::new(
            function_table.init_function_address(),
            function_table.main_function_address(),
            function_table.close_function_address(),
            transfer_request.target_address(),
            transfer_request.byte_count(),
            transfer_request.disc_offset_word_units(),
        ))
    }

    pub fn from_surface_word_values(
        report_stub_word_value: u32,
        init_function_address: u32,
        main_function_address: u32,
        close_function_address: u32,
        transfer_target_address: u32,
        transfer_byte_count: u32,
        transfer_disc_offset_word_units: u32,
    ) -> Result<Self, DolrusError> {
        Self::from_bootstrap_surface_values(
            report_stub_word_value,
            GameCubeApploaderEntryFunctionTable::from_surface_word_values(init_function_address, main_function_address, close_function_address),
            GameCubeApploaderTransferRequest::from_surface_word_values(transfer_target_address, transfer_byte_count, transfer_disc_offset_word_units),
        )
    }

    pub fn validate_required_callback_functions(
        self,
        phase_label: &str,
        init_function_is_required: bool,
        main_function_is_required: bool,
        close_function_is_required: bool,
    ) -> Result<Self, DolrusError> {
        let apploader_bootstrap_surface = GameCubeBootstrapApploaderSurface::new();
        validate_gc_wii_apploader_required_callback_functions(
            &apploader_bootstrap_surface,
            GcWiiApploaderRequiredCallbackFunctions::new(
                "gamecube machine",
                phase_label,
                self.init_function_address(),
                self.main_function_address(),
                self.close_function_address(),
                init_function_is_required,
                main_function_is_required,
                close_function_is_required,
            ),
        )?;

        Ok(self)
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

    pub const fn entry_function_table(self) -> GameCubeApploaderEntryFunctionTable {
        GameCubeApploaderEntryFunctionTable::new(self.init_function_address, self.main_function_address, self.close_function_address)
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

    pub const fn transfer_request(self) -> GameCubeApploaderTransferRequest {
        GameCubeApploaderTransferRequest::new(self.transfer_target_address, self.transfer_byte_count, self.transfer_disc_offset_word_units)
    }

    pub const fn transfer_disc_offset_bytes(self) -> u64 {
        (self.transfer_disc_offset_word_units as u64) << 2
    }
}

#[cfg(test)]
mod tests {
    use super::GameCubeApploaderBootstrapState;
    use crate::{GameCubeApploaderEntryFunctionTable, GameCubeApploaderTransferRequest};

    #[test]
    fn reconstructs_a_typed_apploader_bootstrap_state_from_surface_values() {
        let bootstrap_state =
            GameCubeApploaderBootstrapState::from_surface_word_values(0x4E80_0020, 0x8120_0040, 0x8120_0060, 0x8120_00A0, 0x8000_3100, 0x240, 0x0C00).unwrap();

        assert_eq!(
            bootstrap_state,
            GameCubeApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0x8120_00A0, 0x8000_3100, 0x240, 0x0C00)
        );
        assert_eq!(bootstrap_state.transfer_disc_offset_bytes(), 0x3000);
        assert_eq!(
            bootstrap_state.entry_function_table(),
            GameCubeApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0060, 0x8120_00A0)
        );
        assert_eq!(
            bootstrap_state.transfer_request(),
            GameCubeApploaderTransferRequest::new(0x8000_3100, 0x240, 0x0C00)
        );
    }

    #[test]
    fn rejects_report_stub_drift() {
        let bootstrap_error = GameCubeApploaderBootstrapState::from_surface_word_values(0x6000_0000, 0, 0, 0, 0, 0, 0).unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "gamecube machine apploader report stub word at 0x81300000 has 0x60000000 instead of 0x4E800020"
        );
    }

    #[test]
    fn validates_required_callback_population_for_a_later_phase() {
        let bootstrap_state = GameCubeApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0x8120_00A0, 0x8000_3100, 0x240, 0x0C00)
            .validate_required_callback_functions("main-dol-ready", true, true, true)
            .unwrap();

        assert_eq!(
            bootstrap_state,
            GameCubeApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0x8120_00A0, 0x8000_3100, 0x240, 0x0C00)
        );
    }

    #[test]
    fn rejects_a_required_main_callback_when_it_is_still_zero() {
        let bootstrap_error = GameCubeApploaderBootstrapState::new(0x8120_0040, 0, 0x8120_00A0, 0, 0, 0)
            .validate_required_callback_functions("main", true, true, false)
            .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "gamecube machine apploader main function word at 0x80003104 is still zero even though the current phase is main"
        );
    }

    #[test]
    fn rejects_a_required_close_callback_when_it_is_still_zero() {
        let bootstrap_error = GameCubeApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0, 0x8000_3100, 0x30, 0x0C00)
            .validate_required_callback_functions("main-dol-ready", true, true, true)
            .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "gamecube machine apploader close function word at 0x80003108 is still zero even though the current phase is main-dol-ready"
        );
    }
}
