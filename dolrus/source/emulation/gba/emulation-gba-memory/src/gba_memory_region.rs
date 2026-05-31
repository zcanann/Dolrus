use common_errors::DolrusError;
use emulation_common_bus::BusDevice;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMemoryWritePolicy {
    ReadOnly,
    Writable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaMemoryRegion {
    region_name: &'static str,
    bytes: Vec<u8>,
    write_policy: GbaMemoryWritePolicy,
}

impl GbaMemoryRegion {
    pub fn new(
        region_name: &'static str,
        byte_count: usize,
        write_policy: GbaMemoryWritePolicy,
    ) -> Self {
        Self {
            region_name,
            bytes: vec![0; byte_count],
            write_policy,
        }
    }

    pub(crate) fn read_local_u8(
        &self,
        local_address: u32,
    ) -> Result<u8, DolrusError> {
        self.bytes
            .get(local_address as usize)
            .copied()
            .ok_or_else(|| out_of_range_error(self.region_name, local_address))
    }

    pub(crate) fn write_local_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        if self.write_policy == GbaMemoryWritePolicy::ReadOnly {
            return Err(DolrusError::new(format!(
                "{} is read-only at local address 0x{local_address:08X}",
                self.region_name
            )));
        }

        let memory_slot = self
            .bytes
            .get_mut(local_address as usize)
            .ok_or_else(|| out_of_range_error(self.region_name, local_address))?;
        *memory_slot = value;
        Ok(())
    }

    pub(crate) fn read_local_halfword_aligned(
        &self,
        local_address: u32,
    ) -> Result<u16, DolrusError> {
        let local_index = local_address as usize;
        let halfword_bytes = self
            .bytes
            .get(local_index..local_index + 2)
            .ok_or_else(|| out_of_range_error(self.region_name, local_address))?;
        Ok(u16::from_le_bytes([halfword_bytes[0], halfword_bytes[1]]))
    }

    pub(crate) fn read_local_word_aligned(
        &self,
        local_address: u32,
    ) -> Result<u32, DolrusError> {
        let local_index = local_address as usize;
        let word_bytes = self
            .bytes
            .get(local_index..local_index + 4)
            .ok_or_else(|| out_of_range_error(self.region_name, local_address))?;
        Ok(u32::from_le_bytes([word_bytes[0], word_bytes[1], word_bytes[2], word_bytes[3]]))
    }

    pub(crate) fn copy_local_halfwords_aligned(
        &self,
        local_address: u32,
        destination: &mut [u16],
    ) -> Result<(), DolrusError> {
        let local_index = local_address as usize;
        let byte_count = destination.len() * 2;
        let halfword_bytes = self
            .bytes
            .get(local_index..local_index + byte_count)
            .ok_or_else(|| out_of_range_error(self.region_name, local_address))?;

        for (destination_halfword, source_halfword_bytes) in destination.iter_mut().zip(halfword_bytes.chunks_exact(2)) {
            *destination_halfword = u16::from_le_bytes([source_halfword_bytes[0], source_halfword_bytes[1]]);
        }

        Ok(())
    }

    pub(crate) fn read_local_bytes_to_vec(
        &self,
        local_address: u32,
        byte_count: usize,
    ) -> Result<Vec<u8>, DolrusError> {
        Ok(self.read_local_bytes(local_address, byte_count)?.to_vec())
    }

    pub(crate) fn read_local_bytes(
        &self,
        local_address: u32,
        byte_count: usize,
    ) -> Result<&[u8], DolrusError> {
        let local_index = local_address as usize;
        let local_end_index = local_index
            .checked_add(byte_count)
            .ok_or_else(|| DolrusError::new(format!("{} read byte count overflowed", self.region_name)))?;
        self.bytes
            .get(local_index..local_end_index)
            .ok_or_else(|| out_of_range_error(self.region_name, local_address))
    }

    pub(crate) fn write_local_bytes(
        &mut self,
        local_address: u32,
        bytes: &[u8],
    ) -> Result<(), DolrusError> {
        if self.write_policy == GbaMemoryWritePolicy::ReadOnly {
            return Err(DolrusError::new(format!(
                "{} is read-only at local address 0x{local_address:08X}",
                self.region_name
            )));
        }

        let local_index = local_address as usize;
        let local_end_index = local_index
            .checked_add(bytes.len())
            .ok_or_else(|| DolrusError::new(format!("{} write byte count overflowed", self.region_name)))?;
        self.bytes
            .get_mut(local_index..local_end_index)
            .ok_or_else(|| out_of_range_error(self.region_name, local_address))?
            .copy_from_slice(bytes);
        Ok(())
    }

    pub(crate) fn copy_local_bytes_within(
        &mut self,
        source_local_address: u32,
        destination_local_address: u32,
        byte_count: usize,
    ) -> Result<(), DolrusError> {
        if self.write_policy == GbaMemoryWritePolicy::ReadOnly {
            return Err(DolrusError::new(format!(
                "{} is read-only at local address 0x{destination_local_address:08X}",
                self.region_name
            )));
        }

        let source_local_index = source_local_address as usize;
        let source_local_end_index = source_local_index
            .checked_add(byte_count)
            .ok_or_else(|| DolrusError::new(format!("{} copy source byte count overflowed", self.region_name)))?;
        let destination_local_index = destination_local_address as usize;
        let destination_local_end_index = destination_local_index
            .checked_add(byte_count)
            .ok_or_else(|| DolrusError::new(format!("{} copy destination byte count overflowed", self.region_name)))?;
        self.bytes
            .get(source_local_index..source_local_end_index)
            .ok_or_else(|| out_of_range_error(self.region_name, source_local_address))?;
        self.bytes
            .get(destination_local_index..destination_local_end_index)
            .ok_or_else(|| out_of_range_error(self.region_name, destination_local_address))?;
        self.bytes
            .copy_within(source_local_index..source_local_end_index, destination_local_index);
        Ok(())
    }

    pub(crate) fn write_local_halfword_aligned(
        &mut self,
        local_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        if self.write_policy == GbaMemoryWritePolicy::ReadOnly {
            return Err(DolrusError::new(format!(
                "{} is read-only at local address 0x{local_address:08X}",
                self.region_name
            )));
        }

        let local_index = local_address as usize;
        let halfword_bytes = self
            .bytes
            .get_mut(local_index..local_index + 2)
            .ok_or_else(|| out_of_range_error(self.region_name, local_address))?;
        halfword_bytes.copy_from_slice(&value.to_le_bytes());
        Ok(())
    }

    pub(crate) fn write_local_word_aligned(
        &mut self,
        local_address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        if self.write_policy == GbaMemoryWritePolicy::ReadOnly {
            return Err(DolrusError::new(format!(
                "{} is read-only at local address 0x{local_address:08X}",
                self.region_name
            )));
        }

        let local_index = local_address as usize;
        let word_bytes = self
            .bytes
            .get_mut(local_index..local_index + 4)
            .ok_or_else(|| out_of_range_error(self.region_name, local_address))?;
        word_bytes.copy_from_slice(&value.to_le_bytes());
        Ok(())
    }

    pub(crate) fn fill_local_pattern(
        &mut self,
        local_address: u32,
        pattern: &[u8],
        repeat_count: usize,
    ) -> Result<(), DolrusError> {
        if self.write_policy == GbaMemoryWritePolicy::ReadOnly {
            return Err(DolrusError::new(format!(
                "{} is read-only at local address 0x{local_address:08X}",
                self.region_name
            )));
        }
        if repeat_count == 0 {
            return Ok(());
        }
        if pattern.is_empty() {
            return Err(DolrusError::new(format!(
                "{} fill pattern is empty at local address 0x{local_address:08X}",
                self.region_name
            )));
        }

        let local_index = local_address as usize;
        let byte_count = pattern
            .len()
            .checked_mul(repeat_count)
            .ok_or_else(|| DolrusError::new(format!("{} fill byte count overflowed", self.region_name)))?;
        let local_end_index = local_index
            .checked_add(byte_count)
            .ok_or_else(|| DolrusError::new(format!("{} fill end address overflowed", self.region_name)))?;
        let destination = self
            .bytes
            .get_mut(local_index..local_end_index)
            .ok_or_else(|| out_of_range_error(self.region_name, local_address))?;
        for chunk in destination.chunks_exact_mut(pattern.len()) {
            chunk.copy_from_slice(pattern);
        }
        Ok(())
    }
}

impl BusDevice for GbaMemoryRegion {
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

fn out_of_range_error(
    region_name: &str,
    local_address: u32,
) -> DolrusError {
    DolrusError::new(format!("{} local address 0x{local_address:08X} is out of range", region_name))
}

#[cfg(test)]
mod tests {
    use emulation_common_bus::BusDevice;

    use super::{GbaMemoryRegion, GbaMemoryWritePolicy};

    #[test]
    fn rejects_runtime_writes_to_read_only_regions() {
        let mut region = GbaMemoryRegion::new("bios", 4, GbaMemoryWritePolicy::ReadOnly);

        let write_error = region.write_u8(1, 0x7F).unwrap_err();

        assert_eq!(write_error.message(), "bios is read-only at local address 0x00000001");
    }

    #[test]
    fn reports_out_of_range_local_reads() {
        let region = GbaMemoryRegion::new("ewram", 2, GbaMemoryWritePolicy::Writable);

        let read_error = region.read_u8(2).unwrap_err();

        assert_eq!(read_error.message(), "ewram local address 0x00000002 is out of range");
    }

    #[test]
    fn fills_repeated_local_patterns() {
        let mut region = GbaMemoryRegion::new("ewram", 8, GbaMemoryWritePolicy::Writable);

        region.fill_local_pattern(2, &[0x34, 0x12], 3).unwrap();

        assert_eq!(region.read_local_halfword_aligned(0).unwrap(), 0x0000);
        assert_eq!(region.read_local_halfword_aligned(2).unwrap(), 0x1234);
        assert_eq!(region.read_local_halfword_aligned(4).unwrap(), 0x1234);
        assert_eq!(region.read_local_halfword_aligned(6).unwrap(), 0x1234);
    }
}
