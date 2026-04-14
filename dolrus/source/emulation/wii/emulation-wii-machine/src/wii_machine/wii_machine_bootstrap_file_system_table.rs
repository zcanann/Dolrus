use common_errors::DolrusError;
use emulation_wii_loader::{WiiBootstrapFileSystemTableLayout, WiiProgramLoadReport};

use crate::wii_main_ram::WiiMainRam;

pub(super) fn stage_bootstrap_file_system_table_image(
    main_ram: &mut WiiMainRam,
    load_report: &WiiProgramLoadReport,
    fst_layout: Option<WiiBootstrapFileSystemTableLayout>,
) -> Result<(), DolrusError> {
    let Some(fst_layout) = fst_layout else {
        return Ok(());
    };
    let fst_image = load_report
        .fst_image()
        .ok_or_else(|| DolrusError::new("wii machine requires a typed FST image in the load report before bootstrap staging can write it into MEM1"))?;

    main_ram.write_bytes(fst_layout.destination_address(), fst_image.bytes())?;
    Ok(())
}
