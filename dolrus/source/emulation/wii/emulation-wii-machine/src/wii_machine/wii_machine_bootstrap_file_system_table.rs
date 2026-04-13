use common_errors::DolrusError;
use emulation_wii_loader::{WiiBootstrapFileSystemTableLayout, WiiProgramLoadReport};

use super::wii_machine_bootstrap_low_memory::{
    WII_MACHINE_ARENA_HIGH_WORD_ADDRESS, WII_MACHINE_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS, WII_MACHINE_FILE_SYSTEM_TABLE_START_WORD_ADDRESS,
};
use crate::wii_main_ram::WiiMainRam;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WiiMachineBootstrapFileSystemTableLayout {
    destination_address: u32,
    maximum_size_bytes: u32,
}

impl WiiMachineBootstrapFileSystemTableLayout {
    pub(crate) const fn new(
        destination_address: u32,
        maximum_size_bytes: u32,
    ) -> Self {
        Self {
            destination_address,
            maximum_size_bytes,
        }
    }

    pub(super) fn from_program_load_report(load_report: &WiiProgramLoadReport) -> Result<Option<Self>, DolrusError> {
        let Some(fst_image) = load_report.fst_image() else {
            return Ok(None);
        };
        let boot_metadata = load_report.decrypted_partition_boot_metadata().ok_or_else(|| {
            DolrusError::new("wii machine requires decrypted partition boot metadata in the load report to derive a file system table bootstrap layout")
        })?;
        let size_bytes = u32::try_from(fst_image.byte_count()).map_err(|_| {
            DolrusError::new(format!(
                "wii machine could not represent file system table size {} as u32",
                fst_image.byte_count()
            ))
        })?;
        let maximum_size_bytes = boot_metadata.fst_maximum_size_bytes();
        if size_bytes > maximum_size_bytes {
            return Err(DolrusError::new(format!(
                "wii machine cannot stage an FST of {size_bytes} bytes into a reserved maximum of {maximum_size_bytes} bytes"
            )));
        }

        let shared_layout = WiiBootstrapFileSystemTableLayout::from_maximum_size_bytes(maximum_size_bytes)?;

        Ok(Some(Self::from_shared_layout(shared_layout)))
    }

    pub(crate) fn from_low_memory_word_values(
        arena_high_word_value: u32,
        file_system_table_start_word_value: u32,
        file_system_table_maximum_size_word_value: u32,
    ) -> Result<Option<Self>, DolrusError> {
        if file_system_table_start_word_value == 0 && file_system_table_maximum_size_word_value == 0 {
            return Ok(None);
        }

        if file_system_table_start_word_value == 0 {
            return Err(DolrusError::new(format!(
                "wii machine low-memory FST handoff at 0x{WII_MACHINE_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS:08X} advertises a maximum size of 0x{file_system_table_maximum_size_word_value:08X} without a start address at 0x{WII_MACHINE_FILE_SYSTEM_TABLE_START_WORD_ADDRESS:08X}"
            )));
        }

        if file_system_table_maximum_size_word_value == 0 {
            return Err(DolrusError::new(format!(
                "wii machine low-memory FST handoff at 0x{WII_MACHINE_FILE_SYSTEM_TABLE_START_WORD_ADDRESS:08X} advertises a start address of 0x{file_system_table_start_word_value:08X} without a maximum size at 0x{WII_MACHINE_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS:08X}"
            )));
        }

        if arena_high_word_value != file_system_table_start_word_value {
            return Err(DolrusError::new(format!(
                "wii machine low-memory arena high word at 0x{WII_MACHINE_ARENA_HIGH_WORD_ADDRESS:08X} has 0x{arena_high_word_value:08X} but the FST start word at 0x{WII_MACHINE_FILE_SYSTEM_TABLE_START_WORD_ADDRESS:08X} has 0x{file_system_table_start_word_value:08X}"
            )));
        }

        let shared_layout = WiiBootstrapFileSystemTableLayout::from_maximum_size_bytes(file_system_table_maximum_size_word_value)?;
        if file_system_table_start_word_value != shared_layout.destination_address() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory FST start word at 0x{WII_MACHINE_FILE_SYSTEM_TABLE_START_WORD_ADDRESS:08X} has 0x{file_system_table_start_word_value:08X} but the canonical start for maximum size 0x{file_system_table_maximum_size_word_value:08X} is 0x{:08X}",
                shared_layout.destination_address()
            )));
        }

        Ok(Some(Self::from_shared_layout(shared_layout)))
    }

    pub const fn destination_address(self) -> u32 {
        self.destination_address
    }

    pub const fn maximum_size_bytes(self) -> u32 {
        self.maximum_size_bytes
    }

    const fn from_shared_layout(shared_layout: WiiBootstrapFileSystemTableLayout) -> Self {
        Self::new(shared_layout.destination_address(), shared_layout.maximum_size_bytes())
    }
}

pub(super) fn stage_bootstrap_file_system_table_image(
    main_ram: &mut WiiMainRam,
    load_report: &WiiProgramLoadReport,
    fst_layout: Option<WiiMachineBootstrapFileSystemTableLayout>,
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

#[cfg(test)]
mod tests {
    use super::WiiMachineBootstrapFileSystemTableLayout;

    #[test]
    fn reconstructs_a_typed_layout_from_matching_low_memory_words() {
        let layout = WiiMachineBootstrapFileSystemTableLayout::from_low_memory_word_values(0x817F_F700, 0x817F_F700, 0x900).unwrap();

        assert_eq!(layout, Some(WiiMachineBootstrapFileSystemTableLayout::new(0x817F_F700, 0x900)));
    }

    #[test]
    fn rejects_inconsistent_low_memory_fst_handoff_words() {
        let layout_error = WiiMachineBootstrapFileSystemTableLayout::from_low_memory_word_values(0x817F_EC60, 0x817F_F700, 0x900).unwrap_err();

        assert_eq!(
            layout_error.message(),
            "wii machine low-memory arena high word at 0x80000034 has 0x817FEC60 but the FST start word at 0x80000038 has 0x817FF700"
        );
    }

    #[test]
    fn rejects_partial_low_memory_fst_handoff_words() {
        let layout_error = WiiMachineBootstrapFileSystemTableLayout::from_low_memory_word_values(0x817F_F700, 0x817F_F700, 0).unwrap_err();

        assert_eq!(
            layout_error.message(),
            "wii machine low-memory FST handoff at 0x80000038 advertises a start address of 0x817FF700 without a maximum size at 0x8000003C"
        );
    }

    #[test]
    fn rejects_self_consistent_but_noncanonical_low_memory_fst_handoff_words() {
        let layout_error = WiiMachineBootstrapFileSystemTableLayout::from_low_memory_word_values(0x817F_F6E0, 0x817F_F6E0, 0x900).unwrap_err();

        assert_eq!(
            layout_error.message(),
            "wii machine low-memory FST start word at 0x80000038 has 0x817FF6E0 but the canonical start for maximum size 0x00000900 is 0x817FF700"
        );
    }
}
