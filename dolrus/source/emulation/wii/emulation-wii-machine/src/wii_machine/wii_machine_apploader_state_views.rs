use common_errors::DolrusError;
use emulation_common_loader::{read_gc_wii_apploader_bootstrap_state_from_surface, validate_gc_wii_phase_requirement};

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
        let bootstrap_state = self.read_apploader_bootstrap_state()?;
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
            bootstrap_state,
        )
    }

    pub(crate) fn read_apploader_bootstrap_state(&self) -> Result<WiiMachineApploaderBootstrapState, DolrusError> {
        let apploader_phase = self.broadway_boot_state.apploader_phase();
        validate_gc_wii_phase_requirement(
            "wii machine",
            "apploader bootstrap state",
            "the entry, init, main, close, boot-dol, or main-dol-ready phase",
            apploader_phase.as_str(),
            matches!(
                apploader_phase,
                crate::WiiMachineApploaderPhase::Entry
                    | crate::WiiMachineApploaderPhase::Init
                    | crate::WiiMachineApploaderPhase::Main
                    | crate::WiiMachineApploaderPhase::Close
                    | crate::WiiMachineApploaderPhase::BootDol
                    | crate::WiiMachineApploaderPhase::MainDolReady
            ),
        )?;

        let bootstrap_state = read_gc_wii_apploader_bootstrap_state_from_surface(
            self.apploader_bootstrap_state,
            apploader_phase.as_str(),
            apploader_phase == crate::WiiMachineApploaderPhase::Main,
            matches!(
                apploader_phase,
                crate::WiiMachineApploaderPhase::Init
                    | crate::WiiMachineApploaderPhase::Main
                    | crate::WiiMachineApploaderPhase::Close
                    | crate::WiiMachineApploaderPhase::BootDol
                    | crate::WiiMachineApploaderPhase::MainDolReady
            ),
            matches!(
                apploader_phase,
                crate::WiiMachineApploaderPhase::Main
                    | crate::WiiMachineApploaderPhase::Close
                    | crate::WiiMachineApploaderPhase::BootDol
                    | crate::WiiMachineApploaderPhase::MainDolReady
            ),
            matches!(
                apploader_phase,
                crate::WiiMachineApploaderPhase::Close | crate::WiiMachineApploaderPhase::BootDol | crate::WiiMachineApploaderPhase::MainDolReady
            ),
            |address| self.read_main_ram_u32(address),
        )?;
        Ok(bootstrap_state)
    }

    pub(crate) fn read_apploader_bootstrap_state_from_main_ram(&self) -> Result<WiiMachineApploaderBootstrapState, DolrusError> {
        let apploader_phase = self.broadway_boot_state.apploader_phase();
        read_gc_wii_apploader_bootstrap_state_from_surface(None, apploader_phase.as_str(), false, false, false, false, |address| {
            self.read_main_ram_u32(address)
        })
    }
}
