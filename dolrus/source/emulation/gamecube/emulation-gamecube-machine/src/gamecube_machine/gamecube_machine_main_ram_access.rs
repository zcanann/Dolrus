use common_errors::DolrusError;

use super::GameCubeMachine;

impl GameCubeMachine {
    #[cfg(test)]
    pub(crate) fn read_main_ram_bytes(
        &self,
        start_address: u32,
        byte_count: usize,
    ) -> Result<&[u8], DolrusError> {
        self.main_ram.read_bytes(start_address, byte_count)
    }

    pub(crate) fn read_main_ram_u32(
        &self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.main_ram.read_u32(address)
    }

    pub(crate) fn read_main_ram_u16(
        &self,
        address: u32,
    ) -> Result<u16, DolrusError> {
        self.main_ram.read_u16(address)
    }

    pub(crate) fn read_main_ram_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        self.main_ram.read_u8(address)
    }

    pub(crate) fn write_main_ram_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.main_ram.write_u32(address, value)
    }

    pub(crate) fn write_main_ram_u16(
        &mut self,
        address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        self.main_ram.write_u16(address, value)
    }

    pub(crate) fn write_main_ram_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.main_ram.write_u8(address, value)
    }
}
