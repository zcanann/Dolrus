use common_errors::DolrusError;

/// Validates that a staged GC/Wii boot entry point targets bytes that will actually exist in RAM.
pub fn validate_gc_wii_staged_entry_point(
    error_prefix: &str,
    image_label: &str,
    load_address: u32,
    byte_count: usize,
    entry_point_address: u32,
) -> Result<(), DolrusError> {
    let exclusive_end_address = u64::from(load_address)
        .checked_add(byte_count as u64)
        .ok_or_else(|| {
            DolrusError::new(format!(
                "{error_prefix} staged {image_label} starting at 0x{load_address:08X} with {byte_count} bytes overflowed the address range"
            ))
        })?;
    let entry_point_address = u64::from(entry_point_address);
    if entry_point_address < u64::from(load_address) || entry_point_address >= exclusive_end_address {
        return Err(DolrusError::new(format!(
            "{error_prefix} entry point 0x{entry_point_address:08X} falls outside staged {image_label} 0x{load_address:08X}..0x{exclusive_end_address:08X}"
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_gc_wii_staged_entry_point;

    #[test]
    fn accepts_entry_points_inside_the_staged_image() {
        validate_gc_wii_staged_entry_point("gc/wii staged entry point", "apploader image", 0x8120_0000, 0x1880, 0x8120_0040).unwrap();
    }

    #[test]
    fn rejects_entry_points_before_the_staged_image() {
        let validation_error =
            validate_gc_wii_staged_entry_point("gc/wii staged entry point", "apploader image", 0x8120_0000, 0x1880, 0x811F_FFFC).unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gc/wii staged entry point entry point 0x811FFFFC falls outside staged apploader image 0x81200000..0x81201880"
        );
    }

    #[test]
    fn rejects_entry_points_at_the_exclusive_end_of_the_staged_image() {
        let validation_error =
            validate_gc_wii_staged_entry_point("gc/wii staged entry point", "apploader image", 0x8120_0000, 0x1880, 0x8120_1880).unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gc/wii staged entry point entry point 0x81201880 falls outside staged apploader image 0x81200000..0x81201880"
        );
    }
}
