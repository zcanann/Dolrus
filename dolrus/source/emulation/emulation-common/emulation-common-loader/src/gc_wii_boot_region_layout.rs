use common_errors::DolrusError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GcWiiBootRegion {
    label: &'static str,
    offset_bytes: u64,
    byte_count: u64,
}

impl GcWiiBootRegion {
    const fn new(
        label: &'static str,
        offset_bytes: u64,
        byte_count: u64,
    ) -> Self {
        Self {
            label,
            offset_bytes,
            byte_count,
        }
    }

    fn exclusive_end_offset_bytes(
        self,
        error_prefix: &str,
    ) -> Result<u64, DolrusError> {
        self.offset_bytes.checked_add(self.byte_count).ok_or_else(|| {
            DolrusError::new(format!(
                "{error_prefix} {} region starting at byte offset 0x{:X} with {} bytes overflowed",
                self.label, self.offset_bytes, self.byte_count
            ))
        })
    }

    fn overlaps(
        self,
        other: Self,
        error_prefix: &str,
    ) -> Result<bool, DolrusError> {
        let self_exclusive_end_offset_bytes = self.exclusive_end_offset_bytes(error_prefix)?;
        let other_exclusive_end_offset_bytes = other.exclusive_end_offset_bytes(error_prefix)?;

        Ok(self.offset_bytes < other_exclusive_end_offset_bytes && other.offset_bytes < self_exclusive_end_offset_bytes)
    }
}

/// Validates shared GC/Wii boot-region reservation rules once callers know which boot windows are present.
pub fn validate_gc_wii_boot_region_layout(
    error_prefix: &str,
    main_dol_offset_bytes: u64,
    main_dol_byte_count: Option<u64>,
    fst_offset_bytes: u64,
    fst_size_bytes: u32,
    fst_maximum_size_bytes: u32,
    apploader_offset_bytes: u64,
    apploader_byte_count: u64,
) -> Result<(), DolrusError> {
    if fst_size_bytes > fst_maximum_size_bytes {
        return Err(DolrusError::new(format!(
            "{error_prefix} fst size {fst_size_bytes} exceeds its reserved maximum {fst_maximum_size_bytes}"
        )));
    }

    let fst_region = GcWiiBootRegion::new("fst", fst_offset_bytes, u64::from(fst_size_bytes));
    let main_dol_region = main_dol_byte_count
        .filter(|byte_count| *byte_count != 0)
        .map(|byte_count| GcWiiBootRegion::new("main dol", main_dol_offset_bytes, byte_count));
    let apploader_region = (apploader_byte_count != 0).then(|| GcWiiBootRegion::new("apploader", apploader_offset_bytes, apploader_byte_count));

    for other_region in main_dol_region.into_iter().chain(apploader_region.into_iter()) {
        if fst_region.overlaps(other_region, error_prefix)? {
            return Err(DolrusError::new(format!(
                "{error_prefix} {} region 0x{:X}..0x{:X} overlaps {} region 0x{:X}..0x{:X}",
                fst_region.label,
                fst_region.offset_bytes,
                fst_region.exclusive_end_offset_bytes(error_prefix)?,
                other_region.label,
                other_region.offset_bytes,
                other_region.exclusive_end_offset_bytes(error_prefix)?,
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_gc_wii_boot_region_layout;

    #[test]
    fn rejects_fst_sizes_that_exceed_the_reserved_maximum() {
        let layout_error =
            validate_gc_wii_boot_region_layout("gc/wii boot region layout", 0x3000, Some(0x200), 0x4000, 0x900, 0x500, 0x2440, 0x1800).unwrap_err();

        assert_eq!(
            layout_error.message(),
            "gc/wii boot region layout fst size 2304 exceeds its reserved maximum 1280"
        );
    }

    #[test]
    fn rejects_main_dol_regions_that_overlap_the_fst_window() {
        let layout_error =
            validate_gc_wii_boot_region_layout("gc/wii boot region layout", 0x3000, Some(0x1800), 0x4000, 0x500, 0x900, 0x2440, 0x1800).unwrap_err();

        assert_eq!(
            layout_error.message(),
            "gc/wii boot region layout fst region 0x4000..0x4500 overlaps main dol region 0x3000..0x4800"
        );
    }

    #[test]
    fn accepts_standard_disc_style_layouts_where_only_the_fst_isolated_window_is_enforced() {
        validate_gc_wii_boot_region_layout("gc/wii boot region layout", 0x3000, Some(0x14E), 0x4000, 0x500, 0x900, 0x2440, 0x18A0).unwrap();
    }
}
