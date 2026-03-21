use common_errors::DolrusError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AddressRange {
    pub start_address: u32,
    pub end_address_inclusive: u32,
}

impl AddressRange {
    pub fn new(
        start_address: u32,
        end_address_inclusive: u32,
    ) -> Result<Self, DolrusError> {
        if start_address > end_address_inclusive {
            return Err(DolrusError::new(format!(
                "address range start 0x{start_address:08X} exceeds end 0x{end_address_inclusive:08X}"
            )));
        }

        Ok(Self {
            start_address,
            end_address_inclusive,
        })
    }

    pub fn contains(
        self,
        address: u32,
    ) -> bool {
        self.start_address <= address && address <= self.end_address_inclusive
    }

    pub fn len(self) -> u64 {
        u64::from(self.end_address_inclusive) - u64::from(self.start_address) + 1
    }

    pub fn overlaps(
        self,
        other: Self,
    ) -> bool {
        self.start_address <= other.end_address_inclusive && other.start_address <= self.end_address_inclusive
    }

    pub fn translate_address(
        self,
        address: u32,
    ) -> Option<u32> {
        self.contains(address).then(|| address - self.start_address)
    }
}

#[cfg(test)]
mod tests {
    use super::AddressRange;

    #[test]
    fn rejects_inverted_ranges() {
        let invalid_range = AddressRange::new(0x0400, 0x03FF).unwrap_err();

        assert_eq!(invalid_range.message(), "address range start 0x00000400 exceeds end 0x000003FF");
    }

    #[test]
    fn reports_overlap_for_shared_addresses() {
        let first_range = AddressRange::new(0x1000, 0x10FF).unwrap();
        let second_range = AddressRange::new(0x10F0, 0x11FF).unwrap();
        let disjoint_range = AddressRange::new(0x1200, 0x12FF).unwrap();

        assert!(first_range.overlaps(second_range));
        assert!(!first_range.overlaps(disjoint_range));
    }

    #[test]
    fn translates_global_addresses_to_local_offsets() {
        let address_range = AddressRange::new(0x0800, 0x08FF).unwrap();

        assert_eq!(address_range.translate_address(0x0800), Some(0));
        assert_eq!(address_range.translate_address(0x0834), Some(0x34));
        assert_eq!(address_range.translate_address(0x0900), None);
    }

    #[test]
    fn translate_address_returns_none_for_out_of_range_addresses_below_the_start_without_panicking() {
        let address_range = AddressRange::new(0x0800, 0x08FF).unwrap();

        assert_eq!(address_range.translate_address(0x07FF), None);
    }

    #[test]
    fn reports_range_lengths_inclusive_of_both_endpoints() {
        let small_range = AddressRange::new(0x0800, 0x08FF).unwrap();
        let full_range = AddressRange::new(0x0000_0000, 0xFFFF_FFFF).unwrap();

        assert_eq!(small_range.len(), 0x100);
        assert_eq!(full_range.len(), 0x1_0000_0000);
    }
}
