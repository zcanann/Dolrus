use common_errors::DolrusError;

use crate::{WiiMachineApploaderBootstrapSurface, WiiMachineApploaderEntryFunctionTable, WiiMachineApploaderPhase, WiiMachineApploaderTransferRequest};

const WII_MACHINE_APPLOADER_REPORT_STUB_RETURN_INSTRUCTION: u32 = 0x4E80_0020;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WiiMachineApploaderBootstrapState {
    apploader_phase: WiiMachineApploaderPhase,
    init_function_address: u32,
    main_function_address: u32,
    close_function_address: u32,
    transfer_target_address: u32,
    transfer_byte_count: u32,
    transfer_disc_offset_word_units: u32,
}

impl WiiMachineApploaderBootstrapState {
    pub(crate) const fn new(
        apploader_phase: WiiMachineApploaderPhase,
        init_function_address: u32,
        main_function_address: u32,
        close_function_address: u32,
        transfer_target_address: u32,
        transfer_byte_count: u32,
        transfer_disc_offset_word_units: u32,
    ) -> Self {
        Self {
            apploader_phase,
            init_function_address,
            main_function_address,
            close_function_address,
            transfer_target_address,
            transfer_byte_count,
            transfer_disc_offset_word_units,
        }
    }

    pub(crate) fn from_boot_state_values(
        apploader_phase: WiiMachineApploaderPhase,
        report_stub_word_value: u32,
        function_table: WiiMachineApploaderEntryFunctionTable,
        transfer_request: WiiMachineApploaderTransferRequest,
    ) -> Result<Self, DolrusError> {
        if !matches!(
            apploader_phase,
            WiiMachineApploaderPhase::Entry
                | WiiMachineApploaderPhase::Init
                | WiiMachineApploaderPhase::Main
                | WiiMachineApploaderPhase::Close
                | WiiMachineApploaderPhase::BootDol
                | WiiMachineApploaderPhase::MainDolReady
        ) {
            return Err(DolrusError::new(format!(
                "wii machine apploader bootstrap state requires the entry, init, main, close, boot-dol, or main-dol-ready phase but the current phase is {}",
                apploader_phase.as_str()
            )));
        }

        let apploader_bootstrap_surface = WiiMachineApploaderBootstrapSurface::new();
        if report_stub_word_value != WII_MACHINE_APPLOADER_REPORT_STUB_RETURN_INSTRUCTION {
            return Err(DolrusError::new(format!(
                "wii machine apploader report stub word at 0x{:08X} has 0x{report_stub_word_value:08X} instead of 0x{WII_MACHINE_APPLOADER_REPORT_STUB_RETURN_INSTRUCTION:08X}",
                apploader_bootstrap_surface.report_stub_address()
            )));
        }

        validate_populated_callback_word(
            apploader_phase,
            apploader_bootstrap_surface.init_function_pointer_address(),
            function_table.init_function_address(),
            "init",
            matches!(
                apploader_phase,
                WiiMachineApploaderPhase::Init
                    | WiiMachineApploaderPhase::Main
                    | WiiMachineApploaderPhase::Close
                    | WiiMachineApploaderPhase::BootDol
                    | WiiMachineApploaderPhase::MainDolReady
            ),
        )?;
        validate_populated_callback_word(
            apploader_phase,
            apploader_bootstrap_surface.main_function_pointer_address(),
            function_table.main_function_address(),
            "main",
            matches!(
                apploader_phase,
                WiiMachineApploaderPhase::Main | WiiMachineApploaderPhase::Close | WiiMachineApploaderPhase::BootDol | WiiMachineApploaderPhase::MainDolReady
            ),
        )?;
        validate_populated_callback_word(
            apploader_phase,
            apploader_bootstrap_surface.close_function_pointer_address(),
            function_table.close_function_address(),
            "close",
            matches!(
                apploader_phase,
                WiiMachineApploaderPhase::Close | WiiMachineApploaderPhase::BootDol | WiiMachineApploaderPhase::MainDolReady
            ),
        )?;

        Ok(Self::new(
            apploader_phase,
            function_table.init_function_address(),
            function_table.main_function_address(),
            function_table.close_function_address(),
            transfer_request.target_address(),
            transfer_request.byte_count(),
            transfer_request.disc_offset_word_units(),
        ))
    }

    #[cfg(test)]
    pub(crate) const fn apploader_phase(self) -> WiiMachineApploaderPhase {
        self.apploader_phase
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
    apploader_phase: WiiMachineApploaderPhase,
    callback_word_address: u32,
    callback_function_address: u32,
    callback_label: &str,
    callback_is_required: bool,
) -> Result<(), DolrusError> {
    if callback_is_required && callback_function_address == 0 {
        return Err(DolrusError::new(format!(
            "wii machine apploader {callback_label} function word at 0x{callback_word_address:08X} is still zero even though the current phase is {}",
            apploader_phase.as_str()
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::WiiMachineApploaderBootstrapState;
    use crate::{WiiMachineApploaderEntryFunctionTable, WiiMachineApploaderPhase, WiiMachineApploaderTransferRequest};

    #[test]
    fn reconstructs_a_typed_apploader_bootstrap_state_from_entry_phase_values() {
        let bootstrap_state = WiiMachineApploaderBootstrapState::from_boot_state_values(
            WiiMachineApploaderPhase::Entry,
            0x4E80_0020,
            WiiMachineApploaderEntryFunctionTable::new(0, 0, 0),
            WiiMachineApploaderTransferRequest::new(0, 0, 0),
        )
        .unwrap();

        assert_eq!(
            bootstrap_state,
            WiiMachineApploaderBootstrapState::new(WiiMachineApploaderPhase::Entry, 0, 0, 0, 0, 0, 0)
        );
        assert_eq!(bootstrap_state.transfer_disc_offset_bytes(), 0);
    }

    #[test]
    fn reconstructs_a_typed_apploader_bootstrap_state_from_main_phase_values() {
        let bootstrap_state = WiiMachineApploaderBootstrapState::from_boot_state_values(
            WiiMachineApploaderPhase::Main,
            0x4E80_0020,
            WiiMachineApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0098, 0x8120_00A0),
            WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00),
        )
        .unwrap();

        assert_eq!(bootstrap_state.apploader_phase(), WiiMachineApploaderPhase::Main);
        assert_eq!(bootstrap_state.init_function_address(), 0x8120_0040);
        assert_eq!(bootstrap_state.main_function_address(), 0x8120_0098);
        assert_eq!(bootstrap_state.close_function_address(), 0x8120_00A0);
        assert_eq!(bootstrap_state.transfer_target_address(), 0x8000_3100);
        assert_eq!(bootstrap_state.transfer_byte_count(), 0x30);
        assert_eq!(bootstrap_state.transfer_disc_offset_word_units(), 0x0C00);
        assert_eq!(bootstrap_state.transfer_disc_offset_bytes(), 0x3000);
    }

    #[test]
    fn rejects_non_apploader_phases() {
        let bootstrap_error = WiiMachineApploaderBootstrapState::from_boot_state_values(
            WiiMachineApploaderPhase::NotStarted,
            0x4E80_0020,
            WiiMachineApploaderEntryFunctionTable::new(0, 0, 0),
            WiiMachineApploaderTransferRequest::new(0, 0, 0),
        )
        .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "wii machine apploader bootstrap state requires the entry, init, main, close, boot-dol, or main-dol-ready phase but the current phase is not-started"
        );
    }

    #[test]
    fn rejects_report_stub_drift() {
        let bootstrap_error = WiiMachineApploaderBootstrapState::from_boot_state_values(
            WiiMachineApploaderPhase::Entry,
            0x6000_0000,
            WiiMachineApploaderEntryFunctionTable::new(0, 0, 0),
            WiiMachineApploaderTransferRequest::new(0, 0, 0),
        )
        .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "wii machine apploader report stub word at 0x81300000 has 0x60000000 instead of 0x4E800020"
        );
    }

    #[test]
    fn rejects_missing_required_callback_addresses_for_the_current_phase() {
        let bootstrap_error = WiiMachineApploaderBootstrapState::from_boot_state_values(
            WiiMachineApploaderPhase::MainDolReady,
            0x4E80_0020,
            WiiMachineApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0098, 0),
            WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00),
        )
        .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "wii machine apploader close function word at 0x80004008 is still zero even though the current phase is main-dol-ready"
        );
    }
}
