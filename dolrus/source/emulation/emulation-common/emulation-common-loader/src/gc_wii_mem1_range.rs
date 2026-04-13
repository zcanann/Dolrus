use common_errors::DolrusError;

const GC_WII_MEM1_BASE_ADDRESS: u32 = 0x8000_0000;
const GC_WII_MEM1_EXCLUSIVE_END_ADDRESS: u64 = 0x8180_0000;

/// Validates that a GC/Wii staging range fits inside the MEM1 window that current machine bootstrap consumes.
pub fn validate_gc_wii_mem1_range(
    error_prefix: &str,
    region_label: &str,
    start_address: u32,
    exclusive_end_address: u64,
) -> Result<(), DolrusError> {
    if u64::from(start_address) < u64::from(GC_WII_MEM1_BASE_ADDRESS) || exclusive_end_address > GC_WII_MEM1_EXCLUSIVE_END_ADDRESS {
        return Err(DolrusError::new(format!(
            "{error_prefix} {region_label} load range 0x{start_address:08X}..0x{exclusive_end_address:08X} falls outside MEM1 0x{GC_WII_MEM1_BASE_ADDRESS:08X}..0x{GC_WII_MEM1_EXCLUSIVE_END_ADDRESS:08X}"
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_gc_wii_mem1_range;

    #[test]
    fn accepts_ranges_that_fit_inside_mem1() {
        validate_gc_wii_mem1_range("gc/wii mem1 range", "section 0", 0x8000_3100, 0x8000_3148).unwrap();
    }

    #[test]
    fn rejects_ranges_that_start_before_mem1() {
        let validation_error = validate_gc_wii_mem1_range("gc/wii mem1 range", "section 0", 0x7FFF_FFFC, 0x8000_0004).unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gc/wii mem1 range section 0 load range 0x7FFFFFFC..0x80000004 falls outside MEM1 0x80000000..0x81800000"
        );
    }

    #[test]
    fn rejects_ranges_that_extend_past_mem1() {
        let validation_error = validate_gc_wii_mem1_range("gc/wii mem1 range", "bss", 0x817F_FFF0, 0x8180_0010).unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gc/wii mem1 range bss load range 0x817FFFF0..0x81800010 falls outside MEM1 0x80000000..0x81800000"
        );
    }
}
