use common_errors::DolrusError;
use emulation_common_loader::{stage_gc_wii_main_dol_payload, validate_gc_wii_staged_main_dol_payload};
use emulation_gamecube_loader::GameCubeProgramLoadReport;

use super::GameCubeMachine;
use crate::GameCubeMachineGekkoBootPhase;

impl GameCubeMachine {
    pub fn stage_main_dol_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
    ) -> Result<(), DolrusError> {
        if self.gekko_boot_state.boot_phase() != GameCubeMachineGekkoBootPhase::BootDol {
            return Err(DolrusError::new(format!(
                "gamecube machine can only stage the main DOL during the boot-dol phase but the current phase is {}",
                self.gekko_boot_state.boot_phase().as_str()
            )));
        }

        let main_dol_image = load_report.main_dol_image();
        let staged_entry_point_address = self.read_main_dol_handoff_state()?.entry_point_address();
        stage_gc_wii_main_dol_payload("gamecube machine", main_dol_image, staged_entry_point_address, |address, bytes| {
            self.main_ram.write_bytes(address, bytes)
        })?;

        self.gekko_boot_state.complete_main_dol_staging()?;
        Ok(())
    }

    pub(crate) fn validate_staged_main_dol_payload(&self) -> Result<(), DolrusError> {
        validate_gc_wii_staged_main_dol_payload("gamecube machine", &self.main_dol_image, |address, byte_count| {
            Ok(self.main_ram.read_bytes(address, byte_count)?.to_vec())
        })
    }
}
