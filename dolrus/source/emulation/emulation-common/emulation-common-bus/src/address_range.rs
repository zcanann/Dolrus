#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AddressRange {
    pub start_address: u32,
    pub end_address_inclusive: u32,
}

impl AddressRange {
    pub fn contains(
        self,
        address: u32,
    ) -> bool {
        self.start_address <= address && address <= self.end_address_inclusive
    }
}
