use common_errors::DolrusError;
use emulation_wii_loader::{WiiBootstrapFileSystemTableLayout, WiiProgramLoadReport};

use super::wii_machine_bootstrap_low_memory::{
    WII_MACHINE_ARENA_HIGH_WORD_ADDRESS, WII_MACHINE_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS, WII_MACHINE_FILE_SYSTEM_TABLE_START_WORD_ADDRESS,
};
use crate::wii_main_ram::WiiMainRam;

pub(super) fn read_bootstrap_file_system_table_layout_from_low_memory_word_values(
    arena_high_word_value: u32,
    file_system_table_start_word_value: u32,
    file_system_table_maximum_size_word_value: u32,
) -> Result<Option<WiiBootstrapFileSystemTableLayout>, DolrusError> {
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

    Ok(Some(shared_layout))
}

pub(super) fn validate_bootstrap_file_system_table_layout_matches_retained_state(
    layout: Option<WiiBootstrapFileSystemTableLayout>,
    retained_layout: Option<WiiBootstrapFileSystemTableLayout>,
) -> Result<Option<WiiBootstrapFileSystemTableLayout>, DolrusError> {
    match (layout, retained_layout) {
        (None, None) => Ok(None),
        (None, Some(retained_layout)) => Err(DolrusError::new(format!(
            "wii machine low-memory FST handoff unexpectedly omitted the retained typed layout that starts at 0x{:08X} with maximum size 0x{:08X}",
            retained_layout.destination_address(),
            retained_layout.maximum_size_bytes(),
        ))),
        (Some(layout), None) => Err(DolrusError::new(format!(
            "wii machine low-memory FST handoff unexpectedly advertises start 0x{:08X} and maximum size 0x{:08X} even though no retained typed layout exists",
            layout.destination_address(),
            layout.maximum_size_bytes(),
        ))),
        (Some(layout), Some(retained_layout)) => {
            if layout != retained_layout {
                return Err(DolrusError::new(format!(
                    "wii machine low-memory FST handoff words at 0x{WII_MACHINE_FILE_SYSTEM_TABLE_START_WORD_ADDRESS:08X}/0x{WII_MACHINE_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS:08X} describe start 0x{:08X} and maximum size 0x{:08X} but the retained typed layout expects start 0x{:08X} and maximum size 0x{:08X}",
                    layout.destination_address(),
                    layout.maximum_size_bytes(),
                    retained_layout.destination_address(),
                    retained_layout.maximum_size_bytes(),
                )));
            }

            Ok(Some(layout))
        }
    }
}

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

#[cfg(test)]
mod tests {
    use emulation_wii_loader::WiiBootstrapFileSystemTableLayout;

    use super::{read_bootstrap_file_system_table_layout_from_low_memory_word_values, validate_bootstrap_file_system_table_layout_matches_retained_state};

    #[test]
    fn reconstructs_a_typed_layout_from_matching_low_memory_words() {
        let layout = read_bootstrap_file_system_table_layout_from_low_memory_word_values(0x817F_F700, 0x817F_F700, 0x900).unwrap();

        assert_eq!(layout, Some(WiiBootstrapFileSystemTableLayout::new(0x817F_F700, 0x900, 0x900)));
    }

    #[test]
    fn rejects_inconsistent_low_memory_fst_handoff_words() {
        let layout_error = read_bootstrap_file_system_table_layout_from_low_memory_word_values(0x817F_EC60, 0x817F_F700, 0x900).unwrap_err();

        assert_eq!(
            layout_error.message(),
            "wii machine low-memory arena high word at 0x80000034 has 0x817FEC60 but the FST start word at 0x80000038 has 0x817FF700"
        );
    }

    #[test]
    fn rejects_partial_low_memory_fst_handoff_words() {
        let layout_error = read_bootstrap_file_system_table_layout_from_low_memory_word_values(0x817F_F700, 0x817F_F700, 0).unwrap_err();

        assert_eq!(
            layout_error.message(),
            "wii machine low-memory FST handoff at 0x80000038 advertises a start address of 0x817FF700 without a maximum size at 0x8000003C"
        );
    }

    #[test]
    fn rejects_self_consistent_but_noncanonical_low_memory_fst_handoff_words() {
        let layout_error = read_bootstrap_file_system_table_layout_from_low_memory_word_values(0x817F_F6E0, 0x817F_F6E0, 0x900).unwrap_err();

        assert_eq!(
            layout_error.message(),
            "wii machine low-memory FST start word at 0x80000038 has 0x817FF6E0 but the canonical start for maximum size 0x00000900 is 0x817FF700"
        );
    }

    #[test]
    fn rejects_canonical_low_memory_fst_handoff_words_that_drift_from_the_retained_layout() {
        let layout_error = validate_bootstrap_file_system_table_layout_matches_retained_state(
            Some(WiiBootstrapFileSystemTableLayout::new(0x817F_F6E0, 0x920, 0x920)),
            Some(WiiBootstrapFileSystemTableLayout::new(0x817F_F700, 0x900, 0x900)),
        )
        .unwrap_err();

        assert_eq!(
            layout_error.message(),
            "wii machine low-memory FST handoff words at 0x80000038/0x8000003C describe start 0x817FF6E0 and maximum size 0x00000920 but the retained typed layout expects start 0x817FF700 and maximum size 0x00000900"
        );
    }
}
