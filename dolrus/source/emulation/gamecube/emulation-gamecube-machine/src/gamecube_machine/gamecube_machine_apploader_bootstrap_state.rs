use common_errors::DolrusError;

use crate::{
    GameCubeMachineApploaderBootstrapSurface, GameCubeMachineApploaderEntryFunctionTable, GameCubeMachineApploaderTransferRequest,
    GameCubeMachineGekkoBootPhase,
};

const GAMECUBE_MACHINE_APPLOADER_REPORT_STUB_RETURN_INSTRUCTION: u32 = 0x4E80_0020;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GameCubeMachineApploaderBootstrapState {
    init_function_address: u32,
    main_function_address: u32,
    close_function_address: u32,
    transfer_target_address: u32,
    transfer_byte_count: u32,
    transfer_disc_offset_word_units: u32,
}

impl GameCubeMachineApploaderBootstrapState {
    pub(crate) const fn new(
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

    pub(crate) fn from_boot_state_values(
        boot_phase: GameCubeMachineGekkoBootPhase,
        report_stub_word_value: u32,
        function_table: GameCubeMachineApploaderEntryFunctionTable,
        transfer_request: GameCubeMachineApploaderTransferRequest,
    ) -> Result<Self, DolrusError> {
        if !matches!(
            boot_phase,
            GameCubeMachineGekkoBootPhase::Entry
                | GameCubeMachineGekkoBootPhase::Init
                | GameCubeMachineGekkoBootPhase::Main
                | GameCubeMachineGekkoBootPhase::Close
                | GameCubeMachineGekkoBootPhase::BootDol
                | GameCubeMachineGekkoBootPhase::MainDolReady
        ) {
            return Err(DolrusError::new(format!(
                "gamecube machine apploader bootstrap state requires the entry, init, main, close, boot-dol, or main-dol-ready phase but the current phase is {}",
                boot_phase.as_str()
            )));
        }

        let apploader_bootstrap_surface = GameCubeMachineApploaderBootstrapSurface::new();
        if report_stub_word_value != GAMECUBE_MACHINE_APPLOADER_REPORT_STUB_RETURN_INSTRUCTION {
            return Err(DolrusError::new(format!(
                "gamecube machine apploader report stub word at 0x{:08X} has 0x{report_stub_word_value:08X} instead of 0x{GAMECUBE_MACHINE_APPLOADER_REPORT_STUB_RETURN_INSTRUCTION:08X}",
                apploader_bootstrap_surface.report_stub_address()
            )));
        }

        validate_populated_callback_word(
            boot_phase,
            apploader_bootstrap_surface.init_function_pointer_address(),
            function_table.init_function_address(),
            "init",
            matches!(
                boot_phase,
                GameCubeMachineGekkoBootPhase::Init
                    | GameCubeMachineGekkoBootPhase::Main
                    | GameCubeMachineGekkoBootPhase::Close
                    | GameCubeMachineGekkoBootPhase::BootDol
                    | GameCubeMachineGekkoBootPhase::MainDolReady
            ),
        )?;
        validate_populated_callback_word(
            boot_phase,
            apploader_bootstrap_surface.main_function_pointer_address(),
            function_table.main_function_address(),
            "main",
            matches!(
                boot_phase,
                GameCubeMachineGekkoBootPhase::Main
                    | GameCubeMachineGekkoBootPhase::Close
                    | GameCubeMachineGekkoBootPhase::BootDol
                    | GameCubeMachineGekkoBootPhase::MainDolReady
            ),
        )?;
        validate_populated_callback_word(
            boot_phase,
            apploader_bootstrap_surface.close_function_pointer_address(),
            function_table.close_function_address(),
            "close",
            matches!(
                boot_phase,
                GameCubeMachineGekkoBootPhase::Close | GameCubeMachineGekkoBootPhase::BootDol | GameCubeMachineGekkoBootPhase::MainDolReady
            ),
        )?;

        Ok(Self::new(
            function_table.init_function_address(),
            function_table.main_function_address(),
            function_table.close_function_address(),
            transfer_request.target_address(),
            transfer_request.byte_count(),
            transfer_request.disc_offset_word_units(),
        ))
    }

    #[cfg(test)]
    pub(crate) const fn init_function_address(self) -> u32 {
        self.init_function_address
    }

    #[cfg(test)]
    pub(crate) const fn main_function_address(self) -> u32 {
        self.main_function_address
    }

    #[cfg(test)]
    pub(crate) const fn close_function_address(self) -> u32 {
        self.close_function_address
    }

    #[cfg(test)]
    pub(crate) const fn transfer_target_address(self) -> u32 {
        self.transfer_target_address
    }

    #[cfg(test)]
    pub(crate) const fn transfer_byte_count(self) -> u32 {
        self.transfer_byte_count
    }

    #[cfg(test)]
    pub(crate) const fn transfer_disc_offset_word_units(self) -> u32 {
        self.transfer_disc_offset_word_units
    }

    #[cfg(test)]
    pub(crate) const fn transfer_disc_offset_bytes(self) -> u64 {
        (self.transfer_disc_offset_word_units as u64) << 2
    }
}

fn validate_populated_callback_word(
    boot_phase: GameCubeMachineGekkoBootPhase,
    callback_word_address: u32,
    callback_function_address: u32,
    callback_label: &str,
    callback_is_required: bool,
) -> Result<(), DolrusError> {
    if callback_is_required && callback_function_address == 0 {
        return Err(DolrusError::new(format!(
            "gamecube machine apploader {callback_label} function word at 0x{callback_word_address:08X} is still zero even though the current phase is {}",
            boot_phase.as_str()
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::GameCubeMachineApploaderBootstrapState;
    use crate::{GameCubeMachineApploaderEntryFunctionTable, GameCubeMachineApploaderTransferRequest, GameCubeMachineGekkoBootPhase};

    #[test]
    fn reconstructs_a_typed_apploader_bootstrap_state_from_entry_phase_values() {
        let bootstrap_state = GameCubeMachineApploaderBootstrapState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::Entry,
            0x4E80_0020,
            GameCubeMachineApploaderEntryFunctionTable::new(0, 0, 0),
            GameCubeMachineApploaderTransferRequest::new(0, 0, 0),
        )
        .unwrap();

        assert_eq!(bootstrap_state, GameCubeMachineApploaderBootstrapState::new(0, 0, 0, 0, 0, 0));
        assert_eq!(bootstrap_state.transfer_disc_offset_bytes(), 0);
    }

    #[test]
    fn reconstructs_a_typed_apploader_bootstrap_state_from_main_phase_values() {
        let bootstrap_state = GameCubeMachineApploaderBootstrapState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::Main,
            0x4E80_0020,
            GameCubeMachineApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0060, 0x8120_00A0),
            GameCubeMachineApploaderTransferRequest::new(0x8000_3100, 0x240, 0x0C00),
        )
        .unwrap();

        assert_eq!(bootstrap_state.init_function_address(), 0x8120_0040);
        assert_eq!(bootstrap_state.main_function_address(), 0x8120_0060);
        assert_eq!(bootstrap_state.close_function_address(), 0x8120_00A0);
        assert_eq!(bootstrap_state.transfer_target_address(), 0x8000_3100);
        assert_eq!(bootstrap_state.transfer_byte_count(), 0x240);
        assert_eq!(bootstrap_state.transfer_disc_offset_word_units(), 0x0C00);
        assert_eq!(bootstrap_state.transfer_disc_offset_bytes(), 0x3000);
    }

    #[test]
    fn rejects_non_apploader_phases() {
        let bootstrap_error = GameCubeMachineApploaderBootstrapState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::Ipl,
            0x4E80_0020,
            GameCubeMachineApploaderEntryFunctionTable::new(0, 0, 0),
            GameCubeMachineApploaderTransferRequest::new(0, 0, 0),
        )
        .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "gamecube machine apploader bootstrap state requires the entry, init, main, close, boot-dol, or main-dol-ready phase but the current phase is ipl"
        );
    }

    #[test]
    fn rejects_a_zero_main_callback_after_the_main_phase_begins() {
        let bootstrap_error = GameCubeMachineApploaderBootstrapState::from_boot_state_values(
            GameCubeMachineGekkoBootPhase::Main,
            0x4E80_0020,
            GameCubeMachineApploaderEntryFunctionTable::new(0x8120_0040, 0, 0x8120_00A0),
            GameCubeMachineApploaderTransferRequest::new(0, 0, 0),
        )
        .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "gamecube machine apploader main function word at 0x80003104 is still zero even though the current phase is main"
        );
    }
}
