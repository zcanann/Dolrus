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

    pub fn replace_contents(
        &mut self,
        contents: &[u8],
    ) -> Result<(), DolrusError> {
        if contents.len() != self.bytes.len() {
            return Err(DolrusError::new(format!(
                "{} expects exactly {} bytes but received {}",
                self.region_name,
                self.bytes.len(),
                contents.len()
            )));
        }

        self.bytes.copy_from_slice(contents);
        Ok(())
    }

    fn read_local_u8(
        &self,
        local_address: u32,
    ) -> Result<u8, DolrusError> {
        self.bytes
            .get(local_address as usize)
            .copied()
            .ok_or_else(|| out_of_range_error(self.region_name, local_address))
    }

    fn write_local_u8(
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
    fn replaces_contents_only_when_the_byte_count_matches() {
        let mut region = GbaMemoryRegion::new("bios", 4, GbaMemoryWritePolicy::ReadOnly);

        let replacement_error = region.replace_contents(&[0x00, 0x11]).unwrap_err();

        assert_eq!(replacement_error.message(), "bios expects exactly 4 bytes but received 2");
    }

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
}
