use common_errors::DolrusError;

use super::WiiMachine;
use crate::WiiMachineApploaderBootstrapState;
#[cfg(test)]
use crate::{WiiMachineApploaderCallbackCompletionState, WiiMachineApploaderCallbackState};

impl WiiMachine {
    #[cfg(test)]
    pub(crate) fn read_apploader_callback_completion_state(&self) -> Result<WiiMachineApploaderCallbackCompletionState, DolrusError> {
        WiiMachineApploaderCallbackCompletionState::from_boot_state_values(
            self.broadway_boot_state.apploader_phase(),
            self.broadway_boot_state.machine_state_register(),
            self.broadway_boot_state.general_purpose_register(1)?,
            self.broadway_boot_state.general_purpose_register(3)?,
            self.broadway_boot_state.call_return_value_is_available(),
            self.broadway_boot_state.link_register(),
            self.broadway_boot_state.program_counter(),
        )
    }

    #[cfg(test)]
    pub(crate) fn read_apploader_callback_state(&self) -> Result<WiiMachineApploaderCallbackState, DolrusError> {
        WiiMachineApploaderCallbackState::from_boot_state_values(
            self.broadway_boot_state.apploader_phase(),
            self.broadway_boot_state.machine_state_register(),
            self.broadway_boot_state.general_purpose_register(1)?,
            self.broadway_boot_state.general_purpose_register(3)?,
            self.broadway_boot_state.general_purpose_register(4)?,
            self.broadway_boot_state.general_purpose_register(5)?,
            self.broadway_boot_state.call_return_value_is_available(),
            self.broadway_boot_state.link_register(),
            self.broadway_boot_state.program_counter(),
            self.apploader_bootstrap_surface,
            self.read_apploader_entry_function_table()?,
        )
    }

    pub(crate) fn read_apploader_bootstrap_state(&self) -> Result<WiiMachineApploaderBootstrapState, DolrusError> {
        let apploader_phase = self.broadway_boot_state.apploader_phase();
        if !matches!(
            apploader_phase,
            crate::WiiMachineApploaderPhase::Entry
                | crate::WiiMachineApploaderPhase::Init
                | crate::WiiMachineApploaderPhase::Main
                | crate::WiiMachineApploaderPhase::Close
                | crate::WiiMachineApploaderPhase::BootDol
                | crate::WiiMachineApploaderPhase::MainDolReady
        ) {
            return Err(DolrusError::new(format!(
                "wii machine apploader bootstrap state requires the entry, init, main, close, boot-dol, or main-dol-ready phase but the current phase is {}",
                apploader_phase.as_str()
            )));
        }

        let bootstrap_state = WiiMachineApploaderBootstrapState::from_bootstrap_surface_values(
            self.read_main_ram_u32(self.apploader_bootstrap_surface.report_stub_address())?,
            self.read_apploader_entry_function_table()?,
            self.read_apploader_transfer_request()?,
        )?;
        validate_apploader_bootstrap_state_for_phase(apploader_phase, bootstrap_state, self.apploader_bootstrap_surface)?;
        Ok(bootstrap_state)
    }
}

fn validate_apploader_bootstrap_state_for_phase(
    apploader_phase: crate::WiiMachineApploaderPhase,
    bootstrap_state: WiiMachineApploaderBootstrapState,
    apploader_bootstrap_surface: crate::WiiMachineApploaderBootstrapSurface,
) -> Result<(), DolrusError> {
    validate_populated_callback_word(
        apploader_phase,
        apploader_bootstrap_surface.init_function_pointer_address(),
        bootstrap_state.init_function_address(),
        "init",
        matches!(
            apploader_phase,
            crate::WiiMachineApploaderPhase::Init
                | crate::WiiMachineApploaderPhase::Main
                | crate::WiiMachineApploaderPhase::Close
                | crate::WiiMachineApploaderPhase::BootDol
                | crate::WiiMachineApploaderPhase::MainDolReady
        ),
    )?;
    validate_populated_callback_word(
        apploader_phase,
        apploader_bootstrap_surface.main_function_pointer_address(),
        bootstrap_state.main_function_address(),
        "main",
        matches!(
            apploader_phase,
            crate::WiiMachineApploaderPhase::Main
                | crate::WiiMachineApploaderPhase::Close
                | crate::WiiMachineApploaderPhase::BootDol
                | crate::WiiMachineApploaderPhase::MainDolReady
        ),
    )?;
    validate_populated_callback_word(
        apploader_phase,
        apploader_bootstrap_surface.close_function_pointer_address(),
        bootstrap_state.close_function_address(),
        "close",
        matches!(
            apploader_phase,
            crate::WiiMachineApploaderPhase::Close | crate::WiiMachineApploaderPhase::BootDol | crate::WiiMachineApploaderPhase::MainDolReady
        ),
    )?;

    Ok(())
}

fn validate_populated_callback_word(
    apploader_phase: crate::WiiMachineApploaderPhase,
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
