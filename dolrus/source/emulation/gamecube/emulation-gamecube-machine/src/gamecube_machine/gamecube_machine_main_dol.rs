use common_errors::DolrusError;
use emulation_gamecube_loader::GameCubeProgramLoadReport;

use super::GameCubeMachine;
use crate::GameCubeMachineGekkoBootPhase;

impl GameCubeMachine {
    pub fn stage_main_dol_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
    ) -> Result<(), DolrusError> {
        let current_phase = self.gekko_boot_state.boot_phase();
        if current_phase == GameCubeMachineGekkoBootPhase::Entry {
            self.gekko_boot_state
                .begin_direct_main_dol(load_report.main_dol_image().entry_point_address());
        } else if current_phase != GameCubeMachineGekkoBootPhase::BootDol {
            return Err(DolrusError::new(format!(
                "gamecube machine can only stage the main DOL during the entry or boot-dol phases but the current phase is {}",
                current_phase.as_str()
            )));
        }

        let main_dol_image = load_report.main_dol_image();
        let staged_entry_point_address = self.gekko_boot_state.program_counter();
        if staged_entry_point_address != main_dol_image.entry_point_address() {
            return Err(DolrusError::new(format!(
                "gamecube machine boot-dol entry point 0x{staged_entry_point_address:08X} does not match the typed main DOL entry point 0x{:08X}",
                main_dol_image.entry_point_address()
            )));
        }

        for section in main_dol_image.sections() {
            self.main_ram
                .write_bytes(section.load_address(), section.bytes())?;
        }
        if main_dol_image.bss_byte_count() != 0 {
            let bss_byte_count = usize::try_from(main_dol_image.bss_byte_count()).map_err(|_| {
                DolrusError::new(format!(
                    "gamecube machine could not represent main DOL bss byte count {} as host usize",
                    main_dol_image.bss_byte_count()
                ))
            })?;
            self.main_ram
                .write_bytes(main_dol_image.bss_start_address(), &vec![0; bss_byte_count])?;
        }

        self.gekko_boot_state.complete_main_dol_staging()?;
        Ok(())
    }
}
