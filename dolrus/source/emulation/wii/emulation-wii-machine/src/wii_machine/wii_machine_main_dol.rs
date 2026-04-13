use common_errors::DolrusError;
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
        if staged_entry_point_address != main_dol_image.entry_point_address() {
            return Err(DolrusError::new(format!(
                "wii machine boot-dol entry point 0x{staged_entry_point_address:08X} does not match the typed main DOL entry point 0x{:08X}",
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
                    "wii machine could not represent main DOL bss byte count {} as host usize",
                    main_dol_image.bss_byte_count()
                ))
            })?;
            self.main_ram
                .write_bytes(main_dol_image.bss_start_address(), &vec![0; bss_byte_count])?;
        }

        self.broadway_boot_state.complete_main_dol_staging()?;
        Ok(())
    }
}
