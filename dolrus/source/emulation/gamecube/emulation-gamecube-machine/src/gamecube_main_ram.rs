use common_errors::DolrusError;

const GAMECUBE_MAIN_RAM_BASE_ADDRESS: u32 = 0x8000_0000;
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

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn read_bytes(
        &self,
        start_address: u32,
        byte_count: usize,
    ) -> Result<&[u8], DolrusError> {
        let (start_offset, end_offset) = self.address_range_to_offsets(start_address, byte_count)?;
        Ok(&self.bytes[start_offset..end_offset])
    }

    fn address_range_to_offsets(
        &self,
        start_address: u32,
        byte_count: usize,
    ) -> Result<(usize, usize), DolrusError> {
        if start_address < GAMECUBE_MAIN_RAM_BASE_ADDRESS {
            return Err(DolrusError::new(format!(
                "gamecube main RAM address 0x{start_address:08X} is below the MEM1 base address 0x{GAMECUBE_MAIN_RAM_BASE_ADDRESS:08X}"
            )));
        }

        let start_offset = usize::try_from(start_address - GAMECUBE_MAIN_RAM_BASE_ADDRESS).map_err(|_| {
            DolrusError::new(format!(
                "gamecube main RAM could not represent address 0x{start_address:08X} as an in-memory offset"
            ))
        })?;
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
    fn rejects_ranges_outside_mem1() {
        let main_ram = GameCubeMainRam::new();

        let read_error = main_ram.read_bytes(0x8180_0000, 4).unwrap_err();

        assert_eq!(
            read_error.message(),
            "gamecube main RAM byte range 0x81800000..0x81800004 exceeds the MEM1 limit 0x81800000"
        );
    }
}
