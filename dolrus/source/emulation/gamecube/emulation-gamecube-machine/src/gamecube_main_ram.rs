use common_errors::DolrusError;

const GAMECUBE_MAIN_RAM_BASE_ADDRESS: u32 = 0x8000_0000;
const GAMECUBE_MAIN_RAM_PHYSICAL_BASE_ADDRESS: u32 = 0x0000_0000;
const GAMECUBE_MAIN_RAM_BYTE_COUNT: usize = 0x0180_0000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GameCubeMainRam {
    bytes: Vec<u8>,
}

impl GameCubeMainRam {
    pub(crate) fn new() -> Self {
        Self {
            bytes: vec![0; GAMECUBE_MAIN_RAM_BYTE_COUNT],
        }
    }

    pub(crate) fn write_bytes(
        &mut self,
        start_address: u32,
        source_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        let (start_offset, end_offset) = self.address_range_to_offsets(start_address, source_bytes.len())?;
        self.bytes[start_offset..end_offset].copy_from_slice(source_bytes);
        Ok(())
    }

    pub(crate) fn write_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.write_bytes(address, &value.to_be_bytes())
    }

    pub(crate) fn write_u16(
        &mut self,
        address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        self.write_bytes(address, &value.to_be_bytes())
    }

    pub(crate) fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.write_bytes(address, &[value])
    }

    pub(crate) fn read_bytes(
        &self,
        start_address: u32,
        byte_count: usize,
    ) -> Result<&[u8], DolrusError> {
        let (start_offset, end_offset) = self.address_range_to_offsets(start_address, byte_count)?;
        Ok(&self.bytes[start_offset..end_offset])
    }

    pub(crate) fn read_u32(
        &self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        let read_bytes = self.read_bytes(address, 4)?;
        let mut fixed_read_bytes = [0; 4];
        fixed_read_bytes.copy_from_slice(read_bytes);
        Ok(u32::from_be_bytes(fixed_read_bytes))
    }

    pub(crate) fn read_u16(
        &self,
        address: u32,
    ) -> Result<u16, DolrusError> {
        let read_bytes = self.read_bytes(address, 2)?;
        let mut fixed_read_bytes = [0; 2];
        fixed_read_bytes.copy_from_slice(read_bytes);
        Ok(u16::from_be_bytes(fixed_read_bytes))
    }

    pub(crate) fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        Ok(self.read_bytes(address, 1)?[0])
    }

    fn address_range_to_offsets(
        &self,
        start_address: u32,
        byte_count: usize,
    ) -> Result<(usize, usize), DolrusError> {
        let start_offset = if (u64::from(start_address) + (byte_count as u64)) <= (self.bytes.len() as u64) {
            usize::try_from(start_address).map_err(|_| {
                DolrusError::new(format!(
                    "gamecube main RAM could not represent physical address 0x{start_address:08X} as an in-memory offset"
                ))
            })?
        } else if start_address >= GAMECUBE_MAIN_RAM_BASE_ADDRESS {
            usize::try_from(start_address - GAMECUBE_MAIN_RAM_BASE_ADDRESS).map_err(|_| {
                DolrusError::new(format!(
                    "gamecube main RAM could not represent cached MEM1 address 0x{start_address:08X} as an in-memory offset"
                ))
            })?
        } else {
            return Err(DolrusError::new(format!(
                "gamecube main RAM address 0x{start_address:08X} is outside the physical MEM1 window 0x{GAMECUBE_MAIN_RAM_PHYSICAL_BASE_ADDRESS:08X}..0x{:08X} and cached MEM1 window 0x{GAMECUBE_MAIN_RAM_BASE_ADDRESS:08X}..0x{:08X}",
                self.bytes.len() as u64,
                u64::from(GAMECUBE_MAIN_RAM_BASE_ADDRESS) + (self.bytes.len() as u64)
            )));
        };
        let end_offset = start_offset.checked_add(byte_count).ok_or_else(|| {
            DolrusError::new(format!(
                "gamecube main RAM byte range starting at 0x{start_address:08X} with {byte_count} bytes overflowed the host offset space"
            ))
        })?;

        if end_offset > self.bytes.len() {
            let exclusive_end_address = u64::from(start_address) + (byte_count as u64);
            return Err(DolrusError::new(format!(
                "gamecube main RAM byte range 0x{start_address:08X}..0x{exclusive_end_address:08X} exceeds the MEM1 limit 0x{:08X}",
                u64::from(GAMECUBE_MAIN_RAM_BASE_ADDRESS) + (self.bytes.len() as u64)
            )));
        }

        Ok((start_offset, end_offset))
    }
}

#[cfg(test)]
mod tests {
    use super::GameCubeMainRam;

    #[test]
    fn stores_and_reads_back_byte_ranges() {
        let mut main_ram = GameCubeMainRam::new();

        main_ram
            .write_bytes(0x8000_4000, &[0x12, 0x34, 0x56, 0x78])
            .unwrap();

        assert_eq!(main_ram.read_bytes(0x8000_4000, 4).unwrap(), &[0x12, 0x34, 0x56, 0x78]);
    }

    #[test]
    fn stores_and_reads_back_big_endian_words() {
        let mut main_ram = GameCubeMainRam::new();

        main_ram.write_u32(0x8000_4000, 0x1234_5678).unwrap();

        assert_eq!(main_ram.read_u32(0x8000_4000).unwrap(), 0x1234_5678);
    }

    #[test]
    fn stores_and_reads_back_big_endian_bytes_and_halfwords() {
        let mut main_ram = GameCubeMainRam::new();

        main_ram.write_u8(0x8000_4001, 0xA5).unwrap();
        main_ram.write_u16(0x8000_4002, 0xEF01).unwrap();

        assert_eq!(main_ram.read_u8(0x8000_4001).unwrap(), 0xA5);
        assert_eq!(main_ram.read_u16(0x8000_4002).unwrap(), 0xEF01);
        assert_eq!(main_ram.read_bytes(0x8000_4000, 4).unwrap(), &[0x00, 0xA5, 0xEF, 0x01]);
    }

    #[test]
    fn aliases_the_physical_mem1_window_to_the_same_backing_storage() {
        let mut main_ram = GameCubeMainRam::new();

        main_ram.write_u32(0x0000_4000, 0x1234_5678).unwrap();

        assert_eq!(main_ram.read_u32(0x8000_4000).unwrap(), 0x1234_5678);
        main_ram.write_u16(0x8000_4002, 0xABCD).unwrap();
        assert_eq!(main_ram.read_u16(0x0000_4002).unwrap(), 0xABCD);
    }

    #[test]
    fn rejects_ranges_outside_mem1() {
        let main_ram = GameCubeMainRam::new();

        let read_error = main_ram.read_bytes(0x8180_0000, 4).unwrap_err();

        assert_eq!(
            read_error.message(),
            "gamecube main RAM byte range 0x81800000..0x81800004 exceeds the MEM1 limit 0x81800000"
        );
    }
}
