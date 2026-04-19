use common_errors::DolrusError;

/// Reads and writes Broadway-visible big-endian values for instruction and data access.
pub trait BroadwayMemoryAccess {
    fn fetch_instruction_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.read_u32(address)
    }

    fn read_address_translation_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.read_u32(address)
    }

    fn read_u8(
        &mut self,
        address: u32,
    ) -> Result<u8, DolrusError>;

    fn read_u16(
        &mut self,
        address: u32,
    ) -> Result<u16, DolrusError>;

    fn read_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError>;

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError>;

    fn write_u16(
        &mut self,
        address: u32,
        value: u16,
    ) -> Result<(), DolrusError>;

    fn write_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError>;
}
