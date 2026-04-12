use common_errors::DolrusError;

/// Reads and writes Broadway-visible 32-bit big-endian words for instruction and data access.
pub trait BroadwayMemoryAccess {
    fn read_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError>;

    fn write_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError>;
}
