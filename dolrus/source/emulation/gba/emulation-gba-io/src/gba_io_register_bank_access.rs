use common_errors::DolrusError;
use emulation_common_bus::BusDevice;

use crate::GBA_IO_REGISTER_WINDOW_BYTE_COUNT;
use crate::gba_io_register_bank::GbaIoRegisterBank;

const GBA_IO_REGION_NAME: &str = "gba io";

impl GbaIoRegisterBank {
    pub fn read_halfword(
        &self,
        local_address: u32,
    ) -> Result<u16, DolrusError> {
        let lower_byte = self.read_u8(local_address)?;
        let upper_byte = self.read_u8(next_local_address(local_address)?)?;

        Ok(u16::from_le_bytes([lower_byte, upper_byte]))
    }

    pub fn write_halfword(
        &mut self,
        local_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        let [lower_byte, upper_byte] = value.to_le_bytes();
        self.write_u8(local_address, lower_byte)?;
        self.write_u8(next_local_address(local_address)?, upper_byte)
    }

    pub(crate) fn read_byte_unchecked(
        &self,
        local_address: u16,
    ) -> u8 {
        self.bytes[usize::from(local_address)]
    }

    pub(crate) fn read_halfword_unchecked(
        &self,
        local_address: u16,
    ) -> u16 {
        let lower_byte = self.read_byte_unchecked(local_address);
        let upper_byte = self.read_byte_unchecked(local_address + 1);
        u16::from_le_bytes([lower_byte, upper_byte])
    }

    pub(crate) fn write_byte_unchecked(
        &mut self,
        local_address: u16,
        value: u8,
    ) {
        self.bytes[usize::from(local_address)] = value;
    }

    pub(crate) fn write_halfword_unchecked(
        &mut self,
        local_address: u16,
        value: u16,
    ) {
        let [lower_byte, upper_byte] = value.to_le_bytes();
        self.write_byte_unchecked(local_address, lower_byte);
        self.write_byte_unchecked(local_address + 1, upper_byte);
    }
}

impl BusDevice for GbaIoRegisterBank {
    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        let local_index = checked_local_index(address)?;
        Ok(self.bytes[local_index])
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        let local_address = checked_local_address(address)?;
        self.write_local_byte(local_address, value);
        Ok(())
    }
}

fn checked_local_address(address: u32) -> Result<u16, DolrusError> {
    checked_local_index(address)?;
    Ok(address as u16)
}

fn checked_local_index(address: u32) -> Result<usize, DolrusError> {
    let local_index = address as usize;
    if local_index >= GBA_IO_REGISTER_WINDOW_BYTE_COUNT {
        return Err(out_of_range_error(address));
    }

    Ok(local_index)
}

fn next_local_address(local_address: u32) -> Result<u32, DolrusError> {
    local_address
        .checked_add(1)
        .ok_or_else(|| out_of_range_error(local_address))
}

fn out_of_range_error(local_address: u32) -> DolrusError {
    DolrusError::new(format!("{GBA_IO_REGION_NAME} local address 0x{local_address:08X} is out of range"))
}
