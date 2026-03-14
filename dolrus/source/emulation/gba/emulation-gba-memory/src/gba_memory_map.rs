use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_common_bus::{AddressRange, AddressTranslation, BusDeviceHandle, MappedBus};

use crate::gba_memory_region::{GbaMemoryRegion, GbaMemoryWritePolicy};

const GBA_BIOS_START_ADDRESS: u32 = 0x0000_0000;
const GBA_BIOS_END_ADDRESS: u32 = 0x0000_3FFF;
const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;

const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_EWRAM_END_ADDRESS: u32 = 0x02FF_FFFF;
const GBA_EWRAM_BYTE_COUNT: usize = 0x0004_0000;

const GBA_IWRAM_START_ADDRESS: u32 = 0x0300_0000;
const GBA_IWRAM_END_ADDRESS: u32 = 0x03FF_FFFF;
const GBA_IWRAM_BYTE_COUNT: usize = 0x0000_8000;

#[derive(Debug)]
pub struct GbaMemoryMap {
    mapped_bus: MappedBus<GbaMemoryRegion>,
    bios_handle: BusDeviceHandle,
}

impl GbaMemoryMap {
    pub fn new() -> Result<Self, DolrusError> {
        let mut mapped_bus = MappedBus::default();
        let bios_handle = mapped_bus.insert_device(GbaMemoryRegion::new("bios", GBA_BIOS_BYTE_COUNT, GbaMemoryWritePolicy::ReadOnly));
        let ewram_handle = mapped_bus.insert_device(GbaMemoryRegion::new("ewram", GBA_EWRAM_BYTE_COUNT, GbaMemoryWritePolicy::Writable));
        let iwram_handle = mapped_bus.insert_device(GbaMemoryRegion::new("iwram", GBA_IWRAM_BYTE_COUNT, GbaMemoryWritePolicy::Writable));

        mapped_bus.register_mapping(bios_handle, AddressRange::new(GBA_BIOS_START_ADDRESS, GBA_BIOS_END_ADDRESS)?)?;
        mapped_bus.register_mapping_with_translation(
            ewram_handle,
            AddressRange::new(GBA_EWRAM_START_ADDRESS, GBA_EWRAM_END_ADDRESS)?,
            AddressTranslation::new(0, GBA_EWRAM_BYTE_COUNT as u64)?,
        )?;
        mapped_bus.register_mapping_with_translation(
            iwram_handle,
            AddressRange::new(GBA_IWRAM_START_ADDRESS, GBA_IWRAM_END_ADDRESS)?,
            AddressTranslation::new(0, GBA_IWRAM_BYTE_COUNT as u64)?,
        )?;

        Ok(Self { mapped_bus, bios_handle })
    }

    pub fn load_bios_bytes(
        &mut self,
        bios_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        let bios_region = self
            .mapped_bus
            .device_mut(self.bios_handle)
            .ok_or_else(|| DolrusError::new("bios region handle is missing from the GBA memory map"))?;

        bios_region.replace_contents(bios_bytes)
    }

    pub fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        self.mapped_bus.read_u8(address)
    }

    pub fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.mapped_bus.write_u8(address, value)
    }

    fn load_halfword_aligned(
        &self,
        aligned_address: u32,
    ) -> Result<u16, DolrusError> {
        let lower_byte = self.read_u8(aligned_address)?;
        let upper_byte = self.read_u8(offset_address(aligned_address, 1)?)?;

        Ok(u16::from_le_bytes([lower_byte, upper_byte]))
    }

    fn load_word_aligned(
        &self,
        aligned_address: u32,
    ) -> Result<u32, DolrusError> {
        let byte_0 = self.read_u8(aligned_address)?;
        let byte_1 = self.read_u8(offset_address(aligned_address, 1)?)?;
        let byte_2 = self.read_u8(offset_address(aligned_address, 2)?)?;
        let byte_3 = self.read_u8(offset_address(aligned_address, 3)?)?;

        Ok(u32::from_le_bytes([byte_0, byte_1, byte_2, byte_3]))
    }

    fn store_halfword_aligned(
        &mut self,
        aligned_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        let [lower_byte, upper_byte] = value.to_le_bytes();
        self.write_u8(aligned_address, lower_byte)?;
        self.write_u8(offset_address(aligned_address, 1)?, upper_byte)
    }

    fn store_word_aligned(
        &mut self,
        aligned_address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
        self.write_u8(aligned_address, byte_0)?;
        self.write_u8(offset_address(aligned_address, 1)?, byte_1)?;
        self.write_u8(offset_address(aligned_address, 2)?, byte_2)?;
        self.write_u8(offset_address(aligned_address, 3)?, byte_3)
    }
}

impl Arm7tdmiMemory for GbaMemoryMap {
    fn load(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(self.read_u8(address)?)),
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let aligned_address = access_width.aligned_address(address);
                let loaded_value = u32::from(self.load_halfword_aligned(aligned_address)?);
                Ok(access_width.apply_load_rotation(address, loaded_value))
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let aligned_address = access_width.aligned_address(address);
                let loaded_value = self.load_word_aligned(aligned_address)?;
                Ok(access_width.apply_load_rotation(address, loaded_value))
            }
        }
    }

    fn store(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => self.write_u8(address, value as u8),
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let aligned_address = access_width.aligned_address(address);
                self.store_halfword_aligned(aligned_address, value as u16)
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let aligned_address = access_width.aligned_address(address);
                self.store_word_aligned(aligned_address, value)
            }
        }
    }
}

fn offset_address(
    base_address: u32,
    offset: u32,
) -> Result<u32, DolrusError> {
    base_address
        .checked_add(offset)
        .ok_or_else(|| DolrusError::new(format!("GBA memory address 0x{base_address:08X} overflowed by 0x{offset:08X}")))
}

#[cfg(test)]
mod tests {
    use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

    use super::GbaMemoryMap;

    #[test]
    fn loads_bios_contents_but_rejects_runtime_writes_to_the_bios_window() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let bios_bytes: Vec<u8> = (0..0x4000).map(|bios_offset| bios_offset as u8).collect();

        memory_map.load_bios_bytes(&bios_bytes).unwrap();

        assert_eq!(memory_map.read_u8(0x0000_1234).unwrap(), 0x34);

        let write_error = memory_map.write_u8(0x0000_0000, 0xAA).unwrap_err();

        assert_eq!(write_error.message(), "bios is read-only at local address 0x00000000");
        assert_eq!(memory_map.read_u8(0x0000_0000).unwrap(), 0x00);
    }

    #[test]
    fn mirrors_ewram_across_the_full_bus_window() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map.write_u8(0x0204_0001, 0x5A).unwrap();

        assert_eq!(memory_map.read_u8(0x0200_0001).unwrap(), 0x5A);
    }

    #[test]
    fn mirrors_iwram_across_the_full_bus_window() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map.write_u8(0x0300_8003, 0xC3).unwrap();

        assert_eq!(memory_map.read_u8(0x0300_0003).unwrap(), 0xC3);
    }

    #[test]
    fn applies_arm7tdmi_unaligned_word_load_rotation_rules() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        memory_map.write_u8(0x0200_0000, 0x44).unwrap();
        memory_map.write_u8(0x0200_0001, 0x33).unwrap();
        memory_map.write_u8(0x0200_0002, 0x22).unwrap();
        memory_map.write_u8(0x0200_0003, 0x11).unwrap();

        let loaded_value = memory_map
            .load(0x0200_0001, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        assert_eq!(loaded_value, 0x4411_2233);
    }

    #[test]
    fn stores_halfwords_at_aligned_addresses_and_truncates_to_sixteen_bits() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .store(0x0300_0003, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234_5678)
            .unwrap();

        assert_eq!(memory_map.read_u8(0x0300_0002).unwrap(), 0x78);
        assert_eq!(memory_map.read_u8(0x0300_0003).unwrap(), 0x56);
        assert_eq!(memory_map.read_u8(0x0300_0004).unwrap(), 0x00);
    }
}
