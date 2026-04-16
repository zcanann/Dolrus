use common_errors::DolrusError;
use emulation_common_loader::{read_gc_wii_apploader_bootstrap_state_from_surface, validate_gc_wii_phase_requirement};

use super::GameCubeMachine;
use crate::GameCubeMachineApploaderBootstrapState;
#[cfg(test)]
use crate::{GameCubeMachineApploaderCallbackCompletionState, GameCubeMachineApploaderCallbackState};

impl GameCubeMachine {
    #[cfg(test)]
    pub(crate) fn read_apploader_callback_completion_state(&self) -> Result<GameCubeMachineApploaderCallbackCompletionState, DolrusError> {
        GameCubeMachineApploaderCallbackCompletionState::from_boot_state_values(
            self.gekko_boot_state.boot_phase(),
            self.gekko_boot_state.machine_state_register(),
            self.gekko_boot_state.general_purpose_register(1)?,
            self.gekko_boot_state.general_purpose_register(2)?,
            self.gekko_boot_state.general_purpose_register(3)?,
            self.gekko_boot_state.general_purpose_register(13)?,
            self.gekko_boot_state.call_return_value_is_available(),
            self.gekko_boot_state.link_register(),
            self.gekko_boot_state.program_counter(),
        )
    }

    #[cfg(test)]
    pub(crate) fn read_apploader_callback_state(&self) -> Result<GameCubeMachineApploaderCallbackState, DolrusError> {
        let bootstrap_state = self.read_apploader_bootstrap_state()?;
        GameCubeMachineApploaderCallbackState::from_boot_state_values(
            self.gekko_boot_state.boot_phase(),
            self.gekko_boot_state.machine_state_register(),
            self.gekko_boot_state.general_purpose_register(1)?,
            self.gekko_boot_state.general_purpose_register(2)?,
            self.gekko_boot_state.general_purpose_register(3)?,
            self.gekko_boot_state.general_purpose_register(4)?,
            self.gekko_boot_state.general_purpose_register(5)?,
            self.gekko_boot_state.general_purpose_register(13)?,
            self.gekko_boot_state.call_return_value_is_available(),
            self.gekko_boot_state.link_register(),
            self.gekko_boot_state.program_counter(),
            bootstrap_state,
        )
    }

    pub(crate) fn read_apploader_bootstrap_state(&self) -> Result<GameCubeMachineApploaderBootstrapState, DolrusError> {
        let boot_phase = self.gekko_boot_state.boot_phase();
        validate_gc_wii_phase_requirement(
            "gamecube machine",
            "apploader bootstrap state",
            "the entry, init, main, close, boot-dol, or main-dol-ready phase",
            boot_phase.as_str(),
            matches!(
                boot_phase,
                crate::GameCubeMachineGekkoBootPhase::Entry
                    | crate::GameCubeMachineGekkoBootPhase::Init
                    | crate::GameCubeMachineGekkoBootPhase::Main
                    | crate::GameCubeMachineGekkoBootPhase::Close
                    | crate::GameCubeMachineGekkoBootPhase::BootDol
                    | crate::GameCubeMachineGekkoBootPhase::MainDolReady
            ),
        )?;

        let bootstrap_state = read_gc_wii_apploader_bootstrap_state_from_surface(
            self.apploader_bootstrap_state,
            boot_phase.as_str(),
            boot_phase == crate::GameCubeMachineGekkoBootPhase::Main,
            matches!(
                boot_phase,
                crate::GameCubeMachineGekkoBootPhase::Init
                    | crate::GameCubeMachineGekkoBootPhase::Main
                    | crate::GameCubeMachineGekkoBootPhase::Close
                    | crate::GameCubeMachineGekkoBootPhase::BootDol
                    | crate::GameCubeMachineGekkoBootPhase::MainDolReady
            ),
            matches!(
                boot_phase,
                crate::GameCubeMachineGekkoBootPhase::Main
                    | crate::GameCubeMachineGekkoBootPhase::Close
                    | crate::GameCubeMachineGekkoBootPhase::BootDol
                    | crate::GameCubeMachineGekkoBootPhase::MainDolReady
            ),
            matches!(
                boot_phase,
                crate::GameCubeMachineGekkoBootPhase::Close
                    | crate::GameCubeMachineGekkoBootPhase::BootDol
                    | crate::GameCubeMachineGekkoBootPhase::MainDolReady
            ),
            |address| self.main_ram.read_u32(address),
        )?;
        Ok(bootstrap_state)
    }

    pub(crate) fn read_apploader_bootstrap_state_from_main_ram(&self) -> Result<GameCubeMachineApploaderBootstrapState, DolrusError> {
        let boot_phase = self.gekko_boot_state.boot_phase();
        read_gc_wii_apploader_bootstrap_state_from_surface(None, boot_phase.as_str(), false, false, false, false, |address| self.main_ram.read_u32(address))
    }
}
