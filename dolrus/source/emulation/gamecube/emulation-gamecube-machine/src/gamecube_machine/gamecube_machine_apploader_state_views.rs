use common_errors::DolrusError;
use emulation_common_loader::validate_gc_wii_phase_requirement;

use super::GameCubeMachine;
use crate::{GameCubeMachineApploaderBootstrapState, GameCubeMachineApploaderTransferRequest};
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

        let bootstrap_state = match self.apploader_bootstrap_state {
            Some(bootstrap_state) => GameCubeMachineApploaderBootstrapState::from_bootstrap_surface_values(
                self.main_ram
                    .read_u32(self.apploader_bootstrap_surface.report_stub_address())?,
                bootstrap_state.entry_function_table(),
                if boot_phase == crate::GameCubeMachineGekkoBootPhase::Main {
                    self.read_apploader_transfer_request_from_main_ram()?
                } else {
                    bootstrap_state.transfer_request()
                },
            )?,
            None => self.read_apploader_bootstrap_state_from_main_ram()?,
        };
        bootstrap_state.validate_required_callback_functions(
            boot_phase.as_str(),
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
        )
    }

    pub(crate) fn read_apploader_bootstrap_state_from_main_ram(&self) -> Result<GameCubeMachineApploaderBootstrapState, DolrusError> {
        GameCubeMachineApploaderBootstrapState::from_surface_word_values(
            self.main_ram
                .read_u32(self.apploader_bootstrap_surface.report_stub_address())?,
            self.main_ram
                .read_u32(self.apploader_bootstrap_surface.init_function_pointer_address())?,
            self.main_ram
                .read_u32(self.apploader_bootstrap_surface.main_function_pointer_address())?,
            self.main_ram.read_u32(
                self.apploader_bootstrap_surface
                    .close_function_pointer_address(),
            )?,
            self.main_ram.read_u32(
                self.apploader_bootstrap_surface
                    .transfer_target_pointer_address(),
            )?,
            self.main_ram.read_u32(
                self.apploader_bootstrap_surface
                    .transfer_length_pointer_address(),
            )?,
            self.main_ram.read_u32(
                self.apploader_bootstrap_surface
                    .transfer_disc_offset_pointer_address(),
            )?,
        )
    }

    fn read_apploader_transfer_request_from_main_ram(&self) -> Result<GameCubeMachineApploaderTransferRequest, DolrusError> {
        Ok(GameCubeMachineApploaderTransferRequest::new(
            self.main_ram.read_u32(
                self.apploader_bootstrap_surface
                    .transfer_target_pointer_address(),
            )?,
            self.main_ram.read_u32(
                self.apploader_bootstrap_surface
                    .transfer_length_pointer_address(),
            )?,
            self.main_ram.read_u32(
                self.apploader_bootstrap_surface
                    .transfer_disc_offset_pointer_address(),
            )?,
        ))
    }
}
