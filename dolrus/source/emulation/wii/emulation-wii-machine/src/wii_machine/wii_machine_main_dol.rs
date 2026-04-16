use common_errors::DolrusError;
use emulation_common_loader::{stage_gc_wii_main_dol_payload, validate_gc_wii_staged_main_dol_payload};
use emulation_wii_loader::WiiProgramLoadReport;

use super::WiiMachine;
use crate::WiiMachineApploaderPhase;

impl WiiMachine {
    pub fn stage_main_dol_from_load_report(
        &mut self,
        load_report: &WiiProgramLoadReport,
    ) -> Result<(), DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::BootDol {
            return Err(DolrusError::new(format!(
                "wii machine can only stage the main DOL during the boot-dol phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        let main_dol_image = load_report
            .main_dol_image()
            .ok_or_else(|| DolrusError::new("wii machine requires a typed main DOL image in the load report before the boot-dol payload can be staged"))?;
        let staged_entry_point_address = self.read_main_dol_handoff_state()?.entry_point_address();
        stage_gc_wii_main_dol_payload("wii machine", main_dol_image, staged_entry_point_address, |address, bytes| {
            self.main_ram.write_bytes(address, bytes)
        })?;

        self.broadway_boot_state.complete_main_dol_staging()?;
        Ok(())
    }

    pub(crate) fn validate_staged_main_dol_payload(&self) -> Result<(), DolrusError> {
        let main_dol_image = self
            .main_dol_image
            .as_ref()
            .ok_or_else(|| DolrusError::new("wii machine requires a retained typed main DOL image before the staged payload can be validated"))?;

        validate_gc_wii_staged_main_dol_payload("wii machine", main_dol_image, |address, byte_count| {
            Ok(self.main_ram.read_bytes(address, byte_count)?.to_vec())
        })
    }
}
