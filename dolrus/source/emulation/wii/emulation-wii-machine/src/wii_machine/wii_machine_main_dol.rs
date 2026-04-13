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

    pub(crate) fn validate_staged_main_dol_payload(&self) -> Result<(), DolrusError> {
        let main_dol_image = self
            .main_dol_image
            .as_ref()
            .ok_or_else(|| DolrusError::new("wii machine requires a retained typed main DOL image before the staged payload can be validated"))?;

        for section in main_dol_image.sections() {
            let staged_section_bytes = self
                .main_ram
                .read_bytes(section.load_address(), section.byte_count())?;
            if let Some((byte_offset, staged_byte, expected_byte)) = find_first_byte_difference(staged_section_bytes, section.bytes()) {
                let byte_address = checked_byte_address(section.load_address(), byte_offset, "section byte")?;
                return Err(DolrusError::new(format!(
                    "wii machine staged main DOL section byte at 0x{byte_address:08X} has 0x{staged_byte:02X} but the retained typed image has 0x{expected_byte:02X}"
                )));
            }
        }

        if main_dol_image.bss_byte_count() != 0 {
            let bss_byte_count = usize::try_from(main_dol_image.bss_byte_count()).map_err(|_| {
                DolrusError::new(format!(
                    "wii machine could not represent main DOL bss byte count {} as host usize",
                    main_dol_image.bss_byte_count()
                ))
            })?;
            let staged_bss_bytes = self
                .main_ram
                .read_bytes(main_dol_image.bss_start_address(), bss_byte_count)?;
            if let Some((byte_offset, staged_byte)) = find_first_non_zero_byte(staged_bss_bytes) {
                let byte_address = checked_byte_address(main_dol_image.bss_start_address(), byte_offset, "bss byte")?;
                return Err(DolrusError::new(format!(
                    "wii machine staged main DOL bss byte at 0x{byte_address:08X} has 0x{staged_byte:02X} instead of 0x00"
                )));
            }
        }

        Ok(())
    }
}

fn find_first_byte_difference(
    actual_bytes: &[u8],
    expected_bytes: &[u8],
) -> Option<(usize, u8, u8)> {
    actual_bytes
        .iter()
        .zip(expected_bytes.iter())
        .enumerate()
        .find_map(|(byte_offset, (&actual_byte, &expected_byte))| (actual_byte != expected_byte).then_some((byte_offset, actual_byte, expected_byte)))
}

fn find_first_non_zero_byte(bytes: &[u8]) -> Option<(usize, u8)> {
    bytes
        .iter()
        .enumerate()
        .find_map(|(byte_offset, &byte_value)| (byte_value != 0).then_some((byte_offset, byte_value)))
}

fn checked_byte_address(
    start_address: u32,
    byte_offset: usize,
    context: &str,
) -> Result<u32, DolrusError> {
    let byte_offset = u32::try_from(byte_offset).map_err(|_| DolrusError::new(format!("wii machine {context} offset {byte_offset} does not fit in u32")))?;
    start_address
        .checked_add(byte_offset)
        .ok_or_else(|| DolrusError::new(format!("wii machine {context} address overflowed from 0x{start_address:08X}")))
}
