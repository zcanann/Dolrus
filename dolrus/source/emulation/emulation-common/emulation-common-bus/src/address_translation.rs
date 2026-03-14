use common_errors::DolrusError;

use crate::AddressRange;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AddressTranslation {
    local_start_address: u32,
    local_window_size: u64,
}

impl AddressTranslation {
    pub fn new(
        local_start_address: u32,
        local_window_size: u64,
    ) -> Result<Self, DolrusError> {
        if local_window_size == 0 {
            return Err(DolrusError::new("address translation local window size must be at least 1"));
        }

        let local_end_address = u64::from(local_start_address) + local_window_size - 1;
        if local_end_address > u64::from(u32::MAX) {
            return Err(DolrusError::new(format!(
                "address translation local window 0x{local_start_address:08X}-0x{local_end_address:08X} exceeds u32 address space"
            )));
        }

        Ok(Self {
            local_start_address,
            local_window_size,
        })
    }

    pub fn identity_for_range(address_range: AddressRange) -> Self {
        Self {
            local_start_address: 0,
            local_window_size: address_range.len(),
        }
    }

    pub const fn local_start_address(self) -> u32 {
        self.local_start_address
    }

    pub const fn local_window_size(self) -> u64 {
        self.local_window_size
    }

    pub fn translate_offset(
        self,
        local_offset: u32,
    ) -> u32 {
        let wrapped_local_offset = u64::from(local_offset) % self.local_window_size;
        let local_address = u64::from(self.local_start_address) + wrapped_local_offset;

        local_address as u32
    }
}

#[cfg(test)]
mod tests {
    use super::AddressTranslation;
    use crate::AddressRange;

    #[test]
    fn rejects_zero_local_window_sizes() {
        let invalid_translation = AddressTranslation::new(0x0000_0000, 0).unwrap_err();

        assert_eq!(invalid_translation.message(), "address translation local window size must be at least 1");
    }

    #[test]
    fn rejects_local_windows_that_exceed_u32_address_space() {
        let invalid_translation = AddressTranslation::new(0xFFFF_FF80, 0x100).unwrap_err();

        assert_eq!(
            invalid_translation.message(),
            "address translation local window 0xFFFFFF80-0x10000007F exceeds u32 address space"
        );
    }

    #[test]
    fn translates_offsets_with_wrapping_and_local_base() {
        let address_translation = AddressTranslation::new(0x0000_8000, 0x100).unwrap();

        assert_eq!(address_translation.translate_offset(0x0020), 0x0000_8020);
        assert_eq!(address_translation.translate_offset(0x01A5), 0x0000_80A5);
    }

    #[test]
    fn creates_identity_translations_from_address_ranges() {
        let address_translation = AddressTranslation::identity_for_range(AddressRange::new(0x0200_0000, 0x0203_FFFF).unwrap());

        assert_eq!(address_translation.local_start_address(), 0);
        assert_eq!(address_translation.local_window_size(), 0x0004_0000);
        assert_eq!(address_translation.translate_offset(0x0000_1234), 0x0000_1234);
    }
}
