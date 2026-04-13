use common_errors::DolrusError;
use emulation_common_loader::GcWiiReservedMem1Region;

use crate::WiiBootstrapFileSystemTableLayout;

const WII_BOOTSTRAP_APPLOADER_CALLBACK_TABLE_START_ADDRESS: u32 = 0x8000_4000;
const WII_BOOTSTRAP_APPLOADER_CALLBACK_TABLE_BYTE_COUNT: u32 = 0x0C;
const WII_BOOTSTRAP_APPLOADER_REPORT_SURFACE_START_ADDRESS: u32 = 0x8130_0000;
const WII_BOOTSTRAP_APPLOADER_REPORT_SURFACE_BYTE_COUNT: u32 = 0x10;

pub fn build_wii_bootstrap_mem1_reservations(fst_maximum_size_bytes: Option<u32>) -> Result<Vec<GcWiiReservedMem1Region>, DolrusError> {
    let mut reserved_regions = vec![
        GcWiiReservedMem1Region::new("wii low-memory disc id", 0x8000_0000, 6),
        GcWiiReservedMem1Region::new("wii low-memory bootstrap words", 0x8000_0020, 0x20),
        GcWiiReservedMem1Region::new("wii low-memory TV mode word", 0x8000_00CC, 4),
        GcWiiReservedMem1Region::new("wii low-memory thread init word", 0x8000_00E4, 4),
        GcWiiReservedMem1Region::new("wii low-memory MEM1 shadow words", 0x8000_00F0, 0x10),
        GcWiiReservedMem1Region::new("wii low-memory EXI words", 0x8000_30C0, 8),
        GcWiiReservedMem1Region::new("wii low-memory boot scratch words", 0x8000_30D8, 0x0A),
        GcWiiReservedMem1Region::new("wii low-memory console type halfword", 0x8000_30E6, 2),
        GcWiiReservedMem1Region::new("wii low-memory apploader state word", 0x8000_30F0, 4),
        GcWiiReservedMem1Region::new("wii low-memory OS init block", 0x8000_315C, 4),
        GcWiiReservedMem1Region::new("wii low-memory running game id block", 0x8000_3180, 8),
        GcWiiReservedMem1Region::new("wii low-memory partition handoff words", 0x8000_3194, 8),
        GcWiiReservedMem1Region::new(
            "wii apploader callback table",
            WII_BOOTSTRAP_APPLOADER_CALLBACK_TABLE_START_ADDRESS,
            WII_BOOTSTRAP_APPLOADER_CALLBACK_TABLE_BYTE_COUNT,
        ),
        GcWiiReservedMem1Region::new(
            "wii apploader report surface",
            WII_BOOTSTRAP_APPLOADER_REPORT_SURFACE_START_ADDRESS,
            WII_BOOTSTRAP_APPLOADER_REPORT_SURFACE_BYTE_COUNT,
        ),
    ];

    let Some(fst_maximum_size_bytes) = fst_maximum_size_bytes else {
        return Ok(reserved_regions);
    };

    let fst_layout = WiiBootstrapFileSystemTableLayout::from_maximum_size_bytes(fst_maximum_size_bytes)?;
    reserved_regions.push(GcWiiReservedMem1Region::new(
        "wii bootstrap FST reservation",
        fst_layout.destination_address(),
        fst_layout.reserved_byte_count(),
    ));

    Ok(reserved_regions)
}

#[cfg(test)]
mod tests {
    use emulation_common_loader::GcWiiReservedMem1Region;

    use super::build_wii_bootstrap_mem1_reservations;

    #[test]
    fn builds_low_memory_and_apploader_reservations_without_a_file_system_table_window() {
        let reserved_regions = build_wii_bootstrap_mem1_reservations(None).unwrap();

        assert_eq!(reserved_regions.len(), 14);
        assert_eq!(reserved_regions[0], GcWiiReservedMem1Region::new("wii low-memory disc id", 0x8000_0000, 6));
        assert_eq!(
            reserved_regions.last().unwrap(),
            &GcWiiReservedMem1Region::new("wii apploader report surface", 0x8130_0000, 0x10)
        );
    }

    #[test]
    fn appends_an_aligned_file_system_table_reservation_when_boot_metadata_is_available() {
        let reserved_regions = build_wii_bootstrap_mem1_reservations(Some(0x900)).unwrap();

        assert_eq!(reserved_regions.len(), 15);
        assert_eq!(
            reserved_regions.last().unwrap(),
            &GcWiiReservedMem1Region::new("wii bootstrap FST reservation", 0x817F_F700, 0x900)
        );
    }

    #[test]
    fn rounds_the_file_system_table_reservation_up_to_the_next_alignment_boundary() {
        let reserved_regions = build_wii_bootstrap_mem1_reservations(Some(0x901)).unwrap();

        assert_eq!(
            reserved_regions.last().unwrap(),
            &GcWiiReservedMem1Region::new("wii bootstrap FST reservation", 0x817F_F6E0, 0x920)
        );
    }
}
