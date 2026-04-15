use common_errors::DolrusError;
use emulation_common_loader::validate_gc_wii_phase_requirement;

use super::WiiMachine;
use crate::{WiiMachineApploaderBootstrapState, WiiMachineApploaderTransferRequest};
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

        let bootstrap_state = match self.apploader_bootstrap_state {
            Some(bootstrap_state) => WiiMachineApploaderBootstrapState::from_bootstrap_surface_values(
                self.read_main_ram_u32(self.apploader_bootstrap_surface.report_stub_address())?,
                bootstrap_state.entry_function_table(),
                if apploader_phase == crate::WiiMachineApploaderPhase::Main {
                    self.read_apploader_transfer_request_from_main_ram()?
                } else {
                    bootstrap_state.transfer_request()
                },
            )?,
            None => self.read_apploader_bootstrap_state_from_main_ram()?,
        };
        bootstrap_state.validate_required_callback_functions(
            apploader_phase.as_str(),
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
        )
    }

    pub(crate) fn read_apploader_bootstrap_state_from_main_ram(&self) -> Result<WiiMachineApploaderBootstrapState, DolrusError> {
        WiiMachineApploaderBootstrapState::from_surface_word_values(
            self.read_main_ram_u32(self.apploader_bootstrap_surface.report_stub_address())?,
            self.read_main_ram_u32(self.apploader_bootstrap_surface.init_function_pointer_address())?,
            self.read_main_ram_u32(self.apploader_bootstrap_surface.main_function_pointer_address())?,
            self.read_main_ram_u32(
                self.apploader_bootstrap_surface
                    .close_function_pointer_address(),
            )?,
            self.read_main_ram_u32(
                self.apploader_bootstrap_surface
                    .transfer_target_pointer_address(),
            )?,
            self.read_main_ram_u32(
                self.apploader_bootstrap_surface
                    .transfer_length_pointer_address(),
            )?,
            self.read_main_ram_u32(
                self.apploader_bootstrap_surface
                    .transfer_disc_offset_pointer_address(),
            )?,
        )
    }

    fn read_apploader_transfer_request_from_main_ram(&self) -> Result<WiiMachineApploaderTransferRequest, DolrusError> {
        Ok(WiiMachineApploaderTransferRequest::from_surface_word_values(
            self.read_main_ram_u32(
                self.apploader_bootstrap_surface
                    .transfer_target_pointer_address(),
            )?,
            self.read_main_ram_u32(
                self.apploader_bootstrap_surface
                    .transfer_length_pointer_address(),
            )?,
            self.read_main_ram_u32(
                self.apploader_bootstrap_surface
                    .transfer_disc_offset_pointer_address(),
            )?,
        ))
    }
}
