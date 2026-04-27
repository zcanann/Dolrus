use common_errors::DolrusError;
use emulation_common_bus::BusDevice;

const GBA_VRAM_BYTE_COUNT: usize = 0x0001_8000;
const GBA_VRAM_LOCAL_WINDOW_MASK: u32 = 0x0001_FFFF;
const GBA_VRAM_UPPER_MIRROR_START_ADDRESS: u32 = 0x0001_8000;
const GBA_VRAM_UPPER_MIRROR_MASK: u32 = 0x0001_7FFF;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaVideoRam {
    bytes: Vec<u8>,
}

impl GbaVideoRam {
    pub fn new() -> Self {
        Self {
            bytes: vec![0; GBA_VRAM_BYTE_COUNT],
        }
    }

    pub(crate) fn read_local_u8(
        &self,
        local_address: u32,
    ) -> Result<u8, DolrusError> {
        let translated_local_address = translate_local_address(local_address);
        self.bytes
            .get(translated_local_address)
            .copied()
            .ok_or_else(|| out_of_range_error(local_address, translated_local_address))
    }

    pub(crate) fn write_local_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        let translated_local_address = translate_local_address(local_address);
        let memory_slot = self
            .bytes
            .get_mut(translated_local_address)
            .ok_or_else(|| out_of_range_error(local_address, translated_local_address))?;
        *memory_slot = value;
        Ok(())
    }

    pub(crate) fn read_local_halfword_aligned(
        &self,
        local_address: u32,
    ) -> Result<u16, DolrusError> {
        let translated_local_address = translate_local_address(local_address);
        let halfword_bytes = self
            .bytes
            .get(translated_local_address..translated_local_address + 2)
            .ok_or_else(|| out_of_range_error(local_address, translated_local_address))?;
        Ok(u16::from_le_bytes([halfword_bytes[0], halfword_bytes[1]]))
    }

    pub(crate) fn read_local_word_aligned(
        &self,
        local_address: u32,
    ) -> Result<u32, DolrusError> {
        let translated_local_address = translate_local_address(local_address);
        let word_bytes = self
            .bytes
            .get(translated_local_address..translated_local_address + 4)
            .ok_or_else(|| out_of_range_error(local_address, translated_local_address))?;
        Ok(u32::from_le_bytes([word_bytes[0], word_bytes[1], word_bytes[2], word_bytes[3]]))
    }

    pub(crate) fn write_local_halfword_aligned(
        &mut self,
        local_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        let translated_local_address = translate_local_address(local_address);
        let halfword_bytes = self
            .bytes
            .get_mut(translated_local_address..translated_local_address + 2)
            .ok_or_else(|| out_of_range_error(local_address, translated_local_address))?;
        halfword_bytes.copy_from_slice(&value.to_le_bytes());
        Ok(())
    }

    pub(crate) fn write_local_word_aligned(
        &mut self,
        local_address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        let translated_local_address = translate_local_address(local_address);
        let word_bytes = self
            .bytes
            .get_mut(translated_local_address..translated_local_address + 4)
            .ok_or_else(|| out_of_range_error(local_address, translated_local_address))?;
        word_bytes.copy_from_slice(&value.to_le_bytes());
        Ok(())
    }

    pub(crate) fn copy_local_halfwords_aligned(
        &self,
        local_address: u32,
        destination: &mut [u16],
    ) -> Result<(), DolrusError> {
        let translated_local_address = translate_local_address(local_address);
        let byte_count = destination.len() * 2;
        let halfword_bytes = self
            .bytes
            .get(translated_local_address..translated_local_address + byte_count)
            .ok_or_else(|| out_of_range_error(local_address, translated_local_address))?;

        for (destination_halfword, source_halfword_bytes) in destination.iter_mut().zip(halfword_bytes.chunks_exact(2)) {
            *destination_halfword = u16::from_le_bytes([source_halfword_bytes[0], source_halfword_bytes[1]]);
        }

        Ok(())
    }

    pub(crate) fn copy_local_bytes(
        &self,
        local_address: u32,
        destination: &mut [u8],
    ) -> Result<(), DolrusError> {
        let translated_local_address = translate_local_address(local_address);
        let source_bytes = self
            .bytes
            .get(translated_local_address..translated_local_address + destination.len())
            .ok_or_else(|| out_of_range_error(local_address, translated_local_address))?;
        destination.copy_from_slice(source_bytes);
        Ok(())
    }
}

impl Default for GbaVideoRam {
    fn default() -> Self {
        Self::new()
    }
}

impl BusDevice for GbaVideoRam {
    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        self.read_local_u8(address)
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.write_local_u8(address, value)
    }
}

fn translate_local_address(local_address: u32) -> usize {
    let mirrored_window_address = local_address & GBA_VRAM_LOCAL_WINDOW_MASK;

    if mirrored_window_address >= GBA_VRAM_UPPER_MIRROR_START_ADDRESS {
        (mirrored_window_address & GBA_VRAM_UPPER_MIRROR_MASK) as usize
    } else {
        mirrored_window_address as usize
    }
}

fn out_of_range_error(
    local_address: u32,
    translated_local_address: usize,
) -> DolrusError {
    DolrusError::new(format!(
        "gba video RAM local address 0x{local_address:08X} translated to out-of-range offset 0x{translated_local_address:08X}"
    ))
}

#[cfg(test)]
mod tests {
    use emulation_common_bus::BusDevice;

    use super::GbaVideoRam;

    #[test]
    fn mirrors_the_upper_32kb_window_into_the_last_32kb_of_vram() {
        let mut video_ram = GbaVideoRam::new();

        video_ram.write_u8(0x0001_8002, 0x7F).unwrap();

        assert_eq!(video_ram.read_u8(0x0001_0002).unwrap(), 0x7F);
    }

    #[test]
    fn wraps_full_region_aliases_by_the_low_17_address_bits() {
        let mut video_ram = GbaVideoRam::new();

        video_ram.write_u8(0x00FF_1234, 0x5A).unwrap();

        assert_eq!(video_ram.read_u8(0x0001_1234).unwrap(), 0x5A);
    }
}
