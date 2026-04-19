use common_errors::DolrusError;
use emulation_powerpc_interpreter::PowerPcBlockAddressTranslationPageTableAccess;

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

    fn write_address_translation_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.write_u32(address, value)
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

pub struct BroadwayPageTableMemoryAccess<'memory, MemoryAccess> {
    memory_access: &'memory mut MemoryAccess,
}

impl<'memory, MemoryAccess> BroadwayPageTableMemoryAccess<'memory, MemoryAccess> {
    pub fn new(memory_access: &'memory mut MemoryAccess) -> Self {
        Self { memory_access }
    }
}

impl<MemoryAccess> PowerPcBlockAddressTranslationPageTableAccess for BroadwayPageTableMemoryAccess<'_, MemoryAccess>
where
    MemoryAccess: BroadwayMemoryAccess,
{
    fn read_page_table_word(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.memory_access.read_address_translation_u32(address)
    }

    fn write_page_table_word(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.memory_access.write_address_translation_u32(address, value)
    }
}
