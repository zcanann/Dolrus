#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PowerPcMainRamCaptureAddressRange {
    start_address: u32,
    end_address_exclusive: u32,
}

impl PowerPcMainRamCaptureAddressRange {
    pub const fn new(
        start_address: u32,
        end_address_exclusive: u32,
    ) -> Self {
        Self {
            start_address,
            end_address_exclusive,
        }
    }

    pub const fn start_address(&self) -> u32 {
        self.start_address
    }

    pub const fn end_address_exclusive(&self) -> u32 {
        self.end_address_exclusive
    }

    pub fn overlaps(
        &self,
        address: u32,
        byte_width: u8,
    ) -> bool {
        let access_start_address = u64::from(address);
        let access_end_address_exclusive = access_start_address + u64::from(byte_width);
        let filter_start_address = u64::from(self.start_address);
        let filter_end_address_exclusive = u64::from(self.end_address_exclusive);

        access_start_address < filter_end_address_exclusive && filter_start_address < access_end_address_exclusive
    }
}
