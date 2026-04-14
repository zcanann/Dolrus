use common_errors::DolrusError;

const WII_BOOTSTRAP_MEM1_TOP_ADDRESS: u32 = 0x8180_0000;
const WII_BOOTSTRAP_FILE_SYSTEM_TABLE_ALIGNMENT_BYTES: u32 = 32;
const WII_BOOTSTRAP_ARENA_HIGH_WORD_ADDRESS: u32 = 0x8000_0034;
const WII_BOOTSTRAP_FILE_SYSTEM_TABLE_START_WORD_ADDRESS: u32 = 0x8000_0038;
const WII_BOOTSTRAP_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS: u32 = 0x8000_003C;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiBootstrapFileSystemTableLayout {
    destination_address: u32,
    maximum_size_bytes: u32,
    reserved_byte_count: u32,
}

impl WiiBootstrapFileSystemTableLayout {
    pub const fn new(
        destination_address: u32,
        maximum_size_bytes: u32,
        reserved_byte_count: u32,
    ) -> Self {
        Self {
            destination_address,
            maximum_size_bytes,
            reserved_byte_count,
        }
    }

    pub fn from_maximum_size_bytes(maximum_size_bytes: u32) -> Result<Self, DolrusError> {
        let reserved_byte_count = align_up_u32(maximum_size_bytes, WII_BOOTSTRAP_FILE_SYSTEM_TABLE_ALIGNMENT_BYTES)?;
        let destination_address = WII_BOOTSTRAP_MEM1_TOP_ADDRESS
            .checked_sub(reserved_byte_count)
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "wii bootstrap file-system-table layout reservation of {reserved_byte_count} bytes exceeds MEM1 top address 0x{WII_BOOTSTRAP_MEM1_TOP_ADDRESS:08X}"
                ))
            })?;

        Ok(Self::new(destination_address, maximum_size_bytes, reserved_byte_count))
    }

    pub fn from_low_memory_word_values(
        arena_high_word_value: u32,
        file_system_table_start_word_value: u32,
        file_system_table_maximum_size_word_value: u32,
    ) -> Result<Option<Self>, DolrusError> {
        if file_system_table_start_word_value == 0 && file_system_table_maximum_size_word_value == 0 {
            return Ok(None);
        }

        if file_system_table_start_word_value == 0 {
            return Err(DolrusError::new(format!(
                "wii machine low-memory FST handoff at 0x{WII_BOOTSTRAP_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS:08X} advertises a maximum size of 0x{file_system_table_maximum_size_word_value:08X} without a start address at 0x{WII_BOOTSTRAP_FILE_SYSTEM_TABLE_START_WORD_ADDRESS:08X}"
            )));
        }

        if file_system_table_maximum_size_word_value == 0 {
            return Err(DolrusError::new(format!(
                "wii machine low-memory FST handoff at 0x{WII_BOOTSTRAP_FILE_SYSTEM_TABLE_START_WORD_ADDRESS:08X} advertises a start address of 0x{file_system_table_start_word_value:08X} without a maximum size at 0x{WII_BOOTSTRAP_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS:08X}"
            )));
        }

        if arena_high_word_value != file_system_table_start_word_value {
            return Err(DolrusError::new(format!(
                "wii machine low-memory arena high word at 0x{WII_BOOTSTRAP_ARENA_HIGH_WORD_ADDRESS:08X} has 0x{arena_high_word_value:08X} but the FST start word at 0x{WII_BOOTSTRAP_FILE_SYSTEM_TABLE_START_WORD_ADDRESS:08X} has 0x{file_system_table_start_word_value:08X}"
            )));
        }

        let layout = Self::from_maximum_size_bytes(file_system_table_maximum_size_word_value)?;
        if file_system_table_start_word_value != layout.destination_address() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory FST start word at 0x{WII_BOOTSTRAP_FILE_SYSTEM_TABLE_START_WORD_ADDRESS:08X} has 0x{file_system_table_start_word_value:08X} but the canonical start for maximum size 0x{file_system_table_maximum_size_word_value:08X} is 0x{:08X}",
                layout.destination_address()
            )));
        }

        Ok(Some(layout))
    }

    pub const fn destination_address(self) -> u32 {
        self.destination_address
    }

    pub const fn maximum_size_bytes(self) -> u32 {
        self.maximum_size_bytes
    }

    pub const fn reserved_byte_count(self) -> u32 {
        self.reserved_byte_count
    }

    pub fn validate_optional_matches_retained_state(
        layout: Option<Self>,
        retained_layout: Option<Self>,
    ) -> Result<Option<Self>, DolrusError> {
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
                        "wii machine low-memory FST handoff words at 0x80000038/0x8000003C describe start 0x{:08X} and maximum size 0x{:08X} but the retained typed layout expects start 0x{:08X} and maximum size 0x{:08X}",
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
}

fn align_up_u32(
    value: u32,
    alignment_bytes: u32,
) -> Result<u32, DolrusError> {
    if alignment_bytes == 0 {
        return Err(DolrusError::new(
            "wii bootstrap file-system-table layout cannot align a reservation to zero bytes",
        ));
    }

    let alignment_mask = alignment_bytes
        .checked_sub(1)
        .ok_or_else(|| DolrusError::new("wii bootstrap file-system-table layout alignment subtraction underflowed"))?;
    value
        .checked_add(alignment_mask)
        .map(|aligned_value| aligned_value & !alignment_mask)
        .ok_or_else(|| DolrusError::new(format!("wii bootstrap file-system-table layout alignment overflowed for {value} bytes")))
}

#[cfg(test)]
mod tests {
    use super::WiiBootstrapFileSystemTableLayout;

    #[test]
    fn builds_the_canonical_layout_for_an_already_aligned_maximum_size() {
        let layout = WiiBootstrapFileSystemTableLayout::from_maximum_size_bytes(0x900).unwrap();

        assert_eq!(layout, WiiBootstrapFileSystemTableLayout::new(0x817F_F700, 0x900, 0x900));
    }

    #[test]
    fn rounds_the_reserved_byte_count_up_for_unaligned_maximum_sizes() {
        let layout = WiiBootstrapFileSystemTableLayout::from_maximum_size_bytes(0x901).unwrap();

        assert_eq!(layout, WiiBootstrapFileSystemTableLayout::new(0x817F_F6E0, 0x901, 0x920));
    }

    #[test]
    fn reconstructs_a_typed_layout_from_matching_low_memory_words() {
        let layout = WiiBootstrapFileSystemTableLayout::from_low_memory_word_values(0x817F_F700, 0x817F_F700, 0x900).unwrap();

        assert_eq!(layout, Some(WiiBootstrapFileSystemTableLayout::new(0x817F_F700, 0x900, 0x900)));
    }

    #[test]
    fn rejects_inconsistent_low_memory_fst_handoff_words() {
        let layout_error = WiiBootstrapFileSystemTableLayout::from_low_memory_word_values(0x817F_EC60, 0x817F_F700, 0x900).unwrap_err();

        assert_eq!(
            layout_error.message(),
            "wii machine low-memory arena high word at 0x80000034 has 0x817FEC60 but the FST start word at 0x80000038 has 0x817FF700"
        );
    }

    #[test]
    fn rejects_partial_low_memory_fst_handoff_words() {
        let layout_error = WiiBootstrapFileSystemTableLayout::from_low_memory_word_values(0x817F_F700, 0x817F_F700, 0).unwrap_err();

        assert_eq!(
            layout_error.message(),
            "wii machine low-memory FST handoff at 0x80000038 advertises a start address of 0x817FF700 without a maximum size at 0x8000003C"
        );
    }

    #[test]
    fn rejects_self_consistent_but_noncanonical_low_memory_fst_handoff_words() {
        let layout_error = WiiBootstrapFileSystemTableLayout::from_low_memory_word_values(0x817F_F6E0, 0x817F_F6E0, 0x900).unwrap_err();

        assert_eq!(
            layout_error.message(),
            "wii machine low-memory FST start word at 0x80000038 has 0x817FF6E0 but the canonical start for maximum size 0x00000900 is 0x817FF700"
        );
    }

    #[test]
    fn rejects_retained_layout_drift() {
        let layout_error = WiiBootstrapFileSystemTableLayout::validate_optional_matches_retained_state(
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
