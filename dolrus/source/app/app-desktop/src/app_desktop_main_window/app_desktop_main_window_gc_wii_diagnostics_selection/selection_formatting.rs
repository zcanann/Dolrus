use std::fmt::Write as _;

use common_errors::DolrusError;

pub(crate) fn format_gc_wii_capture_limit(capture_limit: u64) -> String {
    if capture_limit == 0 {
        "unlimited".to_owned()
    } else {
        capture_limit.to_string()
    }
}

pub(crate) fn format_gc_wii_capture_address_range(main_dol_capture_address_range: Option<(u32, u32)>) -> String {
    match main_dol_capture_address_range {
        Some((start_address, end_address_exclusive)) => format!("[{start_address:#010X}, {end_address_exclusive:#010X})"),
        None => "disabled".to_owned(),
    }
}

pub(crate) fn format_gc_wii_common_key_indexes(common_key_indexes: &[u8]) -> String {
    if common_key_indexes.is_empty() {
        return "none".to_owned();
    }

    common_key_indexes
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

pub(crate) fn format_gc_wii_common_key_bytes(common_key_bytes: [u8; 16]) -> String {
    let mut formatted_common_key_bytes = String::with_capacity(common_key_bytes.len() * 2);
    for common_key_byte in common_key_bytes {
        let _ = write!(formatted_common_key_bytes, "{common_key_byte:02X}");
    }

    formatted_common_key_bytes
}

pub(crate) fn parse_gc_wii_common_key_hex(common_key_hex_text: &str) -> Result<[u8; 16], DolrusError> {
    let sanitized_common_key_hex_text = common_key_hex_text
        .trim()
        .strip_prefix("0x")
        .or_else(|| common_key_hex_text.trim().strip_prefix("0X"))
        .unwrap_or(common_key_hex_text.trim())
        .replace('_', "");
    if sanitized_common_key_hex_text.len() != 32 {
        return Err(DolrusError::new(format!(
            "app-desktop expected exactly 32 hex digits for the Wii common key, but received '{}'",
            common_key_hex_text.trim()
        )));
    }

    let mut common_key_bytes = [0u8; 16];
    for byte_index in 0..common_key_bytes.len() {
        let hex_offset = byte_index * 2;
        common_key_bytes[byte_index] = u8::from_str_radix(&sanitized_common_key_hex_text[hex_offset..hex_offset + 2], 16).map_err(|error| {
            DolrusError::new(format!(
                "app-desktop could not parse the Wii common key bytes '{}': {error}",
                common_key_hex_text.trim()
            ))
        })?;
    }

    Ok(common_key_bytes)
}

#[cfg(test)]
mod tests {
    use super::{format_gc_wii_common_key_bytes, parse_gc_wii_common_key_hex};

    #[test]
    fn parse_gc_wii_common_key_hex_accepts_optional_prefixes_and_separators() {
        let common_key_bytes = parse_gc_wii_common_key_hex("0x4242_4242_4242_4242_4242_4242_4242_4242").unwrap();

        assert_eq!(common_key_bytes, [0x42; 16]);
        assert_eq!(format_gc_wii_common_key_bytes(common_key_bytes), "42424242424242424242424242424242");
    }
}
