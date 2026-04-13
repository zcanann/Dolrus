use common_errors::DolrusError;

use crate::{GcWiiExecutableDolImage, validate_gc_wii_mem1_range};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GcWiiReservedMem1Region {
    label: String,
    start_address: u32,
    byte_count: u32,
}

impl GcWiiReservedMem1Region {
    pub fn new(
        label: impl Into<String>,
        start_address: u32,
        byte_count: u32,
    ) -> Self {
        Self {
            label: label.into(),
            start_address,
            byte_count,
        }
    }

    fn exclusive_end_address(
        &self,
        error_prefix: &str,
    ) -> Result<u64, DolrusError> {
        let exclusive_end_address = u64::from(self.start_address) + u64::from(self.byte_count);
        if exclusive_end_address > (u64::from(u32::MAX) + 1) {
            return Err(DolrusError::new(format!(
                "{error_prefix} {} reservation starting at 0x{:08X} with {} bytes overflowed the 32-bit address space",
                self.label, self.start_address, self.byte_count
            )));
        }

        validate_gc_wii_mem1_range(error_prefix, &self.label, self.start_address, exclusive_end_address)?;
        Ok(exclusive_end_address)
    }
}

pub fn validate_gc_wii_main_dol_mem1_reservations(
    error_prefix: &str,
    main_dol_image: &GcWiiExecutableDolImage,
    reserved_regions: &[GcWiiReservedMem1Region],
) -> Result<(), DolrusError> {
    for (section_index, section) in main_dol_image.sections().iter().enumerate() {
        let section_byte_count = u32::try_from(section.byte_count()).map_err(|_| {
            DolrusError::new(format!(
                "{error_prefix} typed main DOL section {section_index} byte count {} does not fit in u32",
                section.byte_count()
            ))
        })?;
        validate_main_dol_region_against_reservations(
            error_prefix,
            format!("typed main DOL section {section_index}"),
            section.load_address(),
            section_byte_count,
            reserved_regions,
        )?;
    }

    validate_main_dol_region_against_reservations(
        error_prefix,
        String::from("typed main DOL bss"),
        main_dol_image.bss_start_address(),
        main_dol_image.bss_byte_count(),
        reserved_regions,
    )?;

    Ok(())
}

pub fn validate_gc_wii_staged_mem1_reservations(
    error_prefix: &str,
    region_label: &str,
    start_address: u32,
    byte_count: u32,
    reserved_regions: &[GcWiiReservedMem1Region],
) -> Result<(), DolrusError> {
    validate_mem1_region_against_reservations(error_prefix, region_label, start_address, byte_count, reserved_regions)
}

fn validate_main_dol_region_against_reservations(
    error_prefix: &str,
    region_label: String,
    start_address: u32,
    byte_count: u32,
    reserved_regions: &[GcWiiReservedMem1Region],
) -> Result<(), DolrusError> {
    validate_mem1_region_against_reservations(error_prefix, &region_label, start_address, byte_count, reserved_regions)
}

fn validate_mem1_region_against_reservations(
    error_prefix: &str,
    region_label: &str,
    start_address: u32,
    byte_count: u32,
    reserved_regions: &[GcWiiReservedMem1Region],
) -> Result<(), DolrusError> {
    if byte_count == 0 {
        return Ok(());
    }

    let exclusive_end_address = u64::from(start_address) + u64::from(byte_count);
    if exclusive_end_address > (u64::from(u32::MAX) + 1) {
        return Err(DolrusError::new(format!(
            "{error_prefix} {region_label} load range starting at 0x{start_address:08X} with {byte_count} bytes overflowed the 32-bit address space"
        )));
    }
    validate_gc_wii_mem1_range(error_prefix, region_label, start_address, exclusive_end_address)?;

    for reserved_region in reserved_regions {
        let reserved_region_exclusive_end_address = reserved_region.exclusive_end_address(error_prefix)?;
        if u64::from(start_address) < reserved_region_exclusive_end_address && u64::from(reserved_region.start_address) < exclusive_end_address {
            return Err(DolrusError::new(format!(
                "{error_prefix} {region_label} load range 0x{start_address:08X}..0x{exclusive_end_address:08X} overlaps {} reservation 0x{:08X}..0x{:08X}",
                reserved_region.label, reserved_region.start_address, reserved_region_exclusive_end_address,
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{GcWiiReservedMem1Region, validate_gc_wii_main_dol_mem1_reservations, validate_gc_wii_staged_mem1_reservations};
    use crate::GcWiiExecutableDolImage;

    #[test]
    fn rejects_main_dol_sections_that_overlap_reserved_mem1_regions() {
        let main_dol_image = GcWiiExecutableDolImage::parse(&build_sample_dol_bytes()).unwrap();
        let reservation = GcWiiReservedMem1Region::new("bootstrap low-memory word", 0x8000_3110, 4);

        let validation_error =
            validate_gc_wii_main_dol_mem1_reservations("gc/wii main dol reservation validation", &main_dol_image, &[reservation]).unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gc/wii main dol reservation validation typed main DOL section 0 load range 0x80003100..0x80003128 overlaps bootstrap low-memory word reservation 0x80003110..0x80003114"
        );
    }

    #[test]
    fn rejects_main_dol_bss_ranges_that_overlap_reserved_mem1_regions() {
        let main_dol_image = GcWiiExecutableDolImage::parse(&build_sample_dol_bytes()).unwrap();
        let reservation = GcWiiReservedMem1Region::new("bootstrap fst reservation", 0x8000_4000, 0x20);

        let validation_error =
            validate_gc_wii_main_dol_mem1_reservations("gc/wii main dol reservation validation", &main_dol_image, &[reservation]).unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gc/wii main dol reservation validation typed main DOL bss load range 0x80004000..0x80004030 overlaps bootstrap fst reservation reservation 0x80004000..0x80004020"
        );
    }

    #[test]
    fn accepts_main_dol_ranges_that_do_not_overlap_reserved_mem1_regions() {
        let main_dol_image = GcWiiExecutableDolImage::parse(&build_sample_dol_bytes()).unwrap();
        let reserved_regions = [
            GcWiiReservedMem1Region::new("bootstrap low-memory disc id", 0x8000_0000, 6),
            GcWiiReservedMem1Region::new("bootstrap fst reservation", 0x817F_F700, 0x900),
        ];

        validate_gc_wii_main_dol_mem1_reservations("gc/wii main dol reservation validation", &main_dol_image, &reserved_regions).unwrap();
    }

    #[test]
    fn rejects_staged_regions_that_overlap_reserved_mem1_regions() {
        let reservation = GcWiiReservedMem1Region::new("retained apploader report surface", 0x8130_0000, 0x10);

        let validation_error = validate_gc_wii_staged_mem1_reservations(
            "gc/wii staged reservation validation",
            "apploader bootstrap image",
            0x8120_0000,
            0x10_0020,
            &[reservation],
        )
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gc/wii staged reservation validation apploader bootstrap image load range 0x81200000..0x81300020 overlaps retained apploader report surface reservation 0x81300000..0x81300010"
        );
    }

    #[test]
    fn rejects_staged_regions_that_extend_past_mem1() {
        let validation_error =
            validate_gc_wii_staged_mem1_reservations("gc/wii staged reservation validation", "apploader bootstrap image", 0x8120_0000, 0x60_0001, &[])
                .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gc/wii staged reservation validation apploader bootstrap image load range 0x81200000..0x81800001 falls outside MEM1 0x80000000..0x81800000"
        );
    }

    fn build_sample_dol_bytes() -> Vec<u8> {
        let mut dol_bytes = vec![0; 0x12E];
        write_big_endian_u32(&mut dol_bytes, 0x00, 0x100);
        write_big_endian_u32(&mut dol_bytes, 0x1C, 0x128);
        write_big_endian_u32(&mut dol_bytes, 0x48, 0x8000_3100);
        write_big_endian_u32(&mut dol_bytes, 0x64, 0x8000_3200);
        write_big_endian_u32(&mut dol_bytes, 0x90, 0x28);
        write_big_endian_u32(&mut dol_bytes, 0xAC, 6);
        write_big_endian_u32(&mut dol_bytes, 0xD8, 0x8000_4000);
        write_big_endian_u32(&mut dol_bytes, 0xDC, 0x30);
        write_big_endian_u32(&mut dol_bytes, 0xE0, 0x8000_3100);
        dol_bytes[0x100..0x128].copy_from_slice(&build_sample_text_section_bytes());
        dol_bytes[0x128..0x12E].copy_from_slice(&[0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
        dol_bytes
    }

    fn build_sample_text_section_bytes() -> [u8; 0x28] {
        let mut text_section_bytes = [0; 0x28];
        write_big_endian_u32(&mut text_section_bytes, 0x00, 0x3C20_816F);
        write_big_endian_u32(&mut text_section_bytes, 0x04, 0x6021_FFF0);
        write_big_endian_u32(&mut text_section_bytes, 0x08, 0x3861_0010);
        write_big_endian_u32(&mut text_section_bytes, 0x0C, 0x6464_0001);
        write_big_endian_u32(&mut text_section_bytes, 0x10, 0x6084_2345);
        write_big_endian_u32(&mut text_section_bytes, 0x14, 0x3CC0_8000);
        write_big_endian_u32(&mut text_section_bytes, 0x18, 0x60C6_3200);
        write_big_endian_u32(&mut text_section_bytes, 0x1C, 0x9086_0000);
        write_big_endian_u32(&mut text_section_bytes, 0x20, 0x80E6_0000);
        write_big_endian_u32(&mut text_section_bytes, 0x24, 0x4800_0000);
        text_section_bytes
    }

    fn write_big_endian_u32(
        destination_bytes: &mut [u8],
        offset: usize,
        value: u32,
    ) {
        destination_bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }
}
