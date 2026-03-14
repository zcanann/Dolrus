use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_common_bus::{AddressRange, AddressTranslation, BusDeviceHandle, MappedBus};
use emulation_gba_cartridge::{GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GbaCartridge};
use emulation_gba_firmware::GbaFirmware;
use emulation_gba_io::GbaIoRegisterBank;

use crate::gba_memory_device::GbaMemoryDevice;
use crate::gba_memory_region::{GbaMemoryRegion, GbaMemoryWritePolicy};

const GBA_BIOS_START_ADDRESS: u32 = 0x0000_0000;
const GBA_BIOS_END_ADDRESS: u32 = 0x0000_3FFF;

const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_EWRAM_END_ADDRESS: u32 = 0x02FF_FFFF;
const GBA_EWRAM_BYTE_COUNT: usize = 0x0004_0000;

const GBA_IWRAM_START_ADDRESS: u32 = 0x0300_0000;
const GBA_IWRAM_END_ADDRESS: u32 = 0x03FF_FFFF;
const GBA_IWRAM_BYTE_COUNT: usize = 0x0000_8000;

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_END_ADDRESS: u32 = 0x0400_03FF;

const GBA_GAME_PAK_ROM0_START_ADDRESS: u32 = 0x0800_0000;
const GBA_GAME_PAK_ROM0_END_ADDRESS: u32 = 0x09FF_FFFF;
const GBA_GAME_PAK_ROM1_START_ADDRESS: u32 = 0x0A00_0000;
const GBA_GAME_PAK_ROM1_END_ADDRESS: u32 = 0x0BFF_FFFF;
const GBA_GAME_PAK_ROM2_START_ADDRESS: u32 = 0x0C00_0000;
const GBA_GAME_PAK_ROM2_END_ADDRESS: u32 = 0x0DFF_FFFF;

#[derive(Debug)]
pub struct GbaMemoryMap {
    mapped_bus: MappedBus<GbaMemoryDevice>,
    firmware_handle: BusDeviceHandle,
    cartridge_handle: BusDeviceHandle,
    io_register_bank_handle: BusDeviceHandle,
}

impl GbaMemoryMap {
    pub fn new() -> Result<Self, DolrusError> {
        let mut mapped_bus = MappedBus::default();
        let firmware_handle = mapped_bus.insert_device(GbaMemoryDevice::Firmware(GbaFirmware::new()));
        let cartridge_handle = mapped_bus.insert_device(GbaMemoryDevice::Cartridge(GbaCartridge::new()));
        let ewram_handle = mapped_bus.insert_device(GbaMemoryDevice::MemoryRegion(GbaMemoryRegion::new(
            "ewram",
            GBA_EWRAM_BYTE_COUNT,
            GbaMemoryWritePolicy::Writable,
        )));
        let iwram_handle = mapped_bus.insert_device(GbaMemoryDevice::MemoryRegion(GbaMemoryRegion::new(
            "iwram",
            GBA_IWRAM_BYTE_COUNT,
            GbaMemoryWritePolicy::Writable,
        )));
        let io_register_bank_handle = mapped_bus.insert_device(GbaMemoryDevice::IoRegisterBank(GbaIoRegisterBank::new()));

        mapped_bus.register_mapping(firmware_handle, AddressRange::new(GBA_BIOS_START_ADDRESS, GBA_BIOS_END_ADDRESS)?)?;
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
        mapped_bus.register_mapping(io_register_bank_handle, AddressRange::new(GBA_IO_START_ADDRESS, GBA_IO_END_ADDRESS)?)?;
        let cartridge_translation = AddressTranslation::new(0, GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u64)?;
        mapped_bus.register_mapping_with_translation(
            cartridge_handle,
            AddressRange::new(GBA_GAME_PAK_ROM0_START_ADDRESS, GBA_GAME_PAK_ROM0_END_ADDRESS)?,
            cartridge_translation,
        )?;
        mapped_bus.register_mapping_with_translation(
            cartridge_handle,
            AddressRange::new(GBA_GAME_PAK_ROM1_START_ADDRESS, GBA_GAME_PAK_ROM1_END_ADDRESS)?,
            cartridge_translation,
        )?;
        mapped_bus.register_mapping_with_translation(
            cartridge_handle,
            AddressRange::new(GBA_GAME_PAK_ROM2_START_ADDRESS, GBA_GAME_PAK_ROM2_END_ADDRESS)?,
            cartridge_translation,
        )?;

        Ok(Self {
            mapped_bus,
            firmware_handle,
            cartridge_handle,
            io_register_bank_handle,
        })
    }

    pub fn firmware(&self) -> Result<&GbaFirmware, DolrusError> {
        self.mapped_bus
            .device(self.firmware_handle)
            .and_then(GbaMemoryDevice::as_firmware)
            .ok_or_else(|| DolrusError::new("gba firmware handle is missing from the GBA memory map"))
    }

    pub fn cartridge(&self) -> Result<&GbaCartridge, DolrusError> {
        self.mapped_bus
            .device(self.cartridge_handle)
            .and_then(GbaMemoryDevice::as_cartridge)
            .ok_or_else(|| DolrusError::new("gba cartridge handle is missing from the GBA memory map"))
    }

    pub fn io_register_bank(&self) -> Result<&GbaIoRegisterBank, DolrusError> {
        self.mapped_bus
            .device(self.io_register_bank_handle)
            .and_then(GbaMemoryDevice::as_io_register_bank)
            .ok_or_else(|| DolrusError::new("gba io register bank handle is missing from the GBA memory map"))
    }

    pub fn io_register_bank_mut(&mut self) -> Result<&mut GbaIoRegisterBank, DolrusError> {
        self.mapped_bus
            .device_mut(self.io_register_bank_handle)
            .and_then(GbaMemoryDevice::as_io_register_bank_mut)
            .ok_or_else(|| DolrusError::new("gba io register bank handle is missing from the GBA memory map"))
    }

    pub fn load_bios_bytes(
        &mut self,
        bios_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        let firmware = self.firmware_mut()?;

        firmware.load_bios_bytes(bios_bytes)
    }

    pub fn load_cartridge_rom_bytes(
        &mut self,
        rom_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.load_rom_bytes(rom_bytes)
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

    fn firmware_mut(&mut self) -> Result<&mut GbaFirmware, DolrusError> {
        self.mapped_bus
            .device_mut(self.firmware_handle)
            .and_then(GbaMemoryDevice::as_firmware_mut)
            .ok_or_else(|| DolrusError::new("gba firmware handle is missing from the GBA memory map"))
    }

    fn cartridge_mut(&mut self) -> Result<&mut GbaCartridge, DolrusError> {
        self.mapped_bus
            .device_mut(self.cartridge_handle)
            .and_then(GbaMemoryDevice::as_cartridge_mut)
            .ok_or_else(|| DolrusError::new("gba cartridge handle is missing from the GBA memory map"))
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
    use emulation_gba_io::{GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET};

    use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
    use emulation_gba_cartridge::GbaCartridgeHeader;
    use emulation_gba_firmware::{GBA_FIRMWARE_BIOS_BYTE_COUNT, GBA_OFFICIAL_BIOS_CHECKSUM, GbaFirmwareImageKind};

    use super::GbaMemoryMap;

    #[test]
    fn routes_the_bios_window_through_the_gba_firmware_device() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
        bios_bytes[0x0000..0x0004].copy_from_slice(&GBA_OFFICIAL_BIOS_CHECKSUM.to_le_bytes());

        memory_map.load_bios_bytes(&bios_bytes).unwrap();

        assert_eq!(memory_map.read_u8(0x0000_0002).unwrap(), 0xAE);
        assert!(memory_map.firmware().unwrap().bios_loaded());
        assert_eq!(memory_map.firmware().unwrap().bios_image_kind(), Some(GbaFirmwareImageKind::OfficialGbaBios));

        let write_error = memory_map.write_u8(0x0000_0000, 0xAA).unwrap_err();

        assert_eq!(write_error.message(), "gba firmware BIOS is read-only at local address 0x00000000");
        assert_eq!(memory_map.read_u8(0x0000_0000).unwrap(), 0x7F);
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

    #[test]
    fn routes_the_mmio_window_through_the_gba_io_register_bank() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        assert_eq!(
            memory_map
                .load(0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x0080
        );

        memory_map
            .store(0x0400_0000 + u32::from(GBA_IO_REGISTER_IE_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword, 0xFFFF)
            .unwrap();

        assert_eq!(
            memory_map
                .load(0x0400_0000 + u32::from(GBA_IO_REGISTER_IE_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x3FFF
        );
    }

    #[test]
    fn exposes_mmio_register_side_effects_through_memory_backed_byte_stores() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        memory_map
            .io_register_bank_mut()
            .unwrap()
            .request_interrupts(0x03FF);

        memory_map
            .store(0x0400_0000 + u32::from(GBA_IO_REGISTER_IF_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword, 0x00F0)
            .unwrap();

        assert_eq!(memory_map.io_register_bank().unwrap().interrupt_request(), 0x030F);
    }

    #[test]
    fn preserves_read_only_mmio_registers_when_accessed_through_the_memory_map() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .store(
                0x0400_0000 + u32::from(GBA_IO_REGISTER_KEYINPUT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0000,
            )
            .unwrap();

        assert_eq!(memory_map.io_register_bank().unwrap().key_input(), 0x03FF);
    }

    #[test]
    fn routes_game_pak_rom_reads_through_the_loaded_cartridge() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
        rom_bytes[0x0000_0000] = 0x44;
        rom_bytes[0x0000_0001] = 0x33;
        rom_bytes[0x0000_1234] = 0xAB;

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        assert_eq!(memory_map.read_u8(0x0800_0000).unwrap(), 0x44);
        assert_eq!(memory_map.read_u8(0x0800_0001).unwrap(), 0x33);
        assert_eq!(memory_map.read_u8(0x0A00_1234).unwrap(), 0xAB);
        assert_eq!(memory_map.read_u8(0x0C00_1234).unwrap(), 0xAB);
        assert_eq!(
            memory_map
                .cartridge()
                .unwrap()
                .header()
                .unwrap()
                .game_code_text(),
            "ABCE"
        );
    }

    #[test]
    fn rejects_runtime_writes_to_the_game_pak_rom_window() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom(0x0002_0000);
        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        let write_error = memory_map.write_u8(0x0800_0000, 0x99).unwrap_err();

        assert_eq!(write_error.message(), "gba cartridge ROM is read-only at local address 0x00000000");
    }

    #[test]
    fn exposes_open_bus_pattern_when_reading_past_the_visible_cartridge_size() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom(0x0002_0000);
        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        assert_eq!(memory_map.read_u8(0x0804_3210).unwrap(), expected_open_bus_byte(0x0004_3210));
        assert_eq!(memory_map.read_u8(0x0A04_3211).unwrap(), expected_open_bus_byte(0x0004_3211));
    }

    fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; rom_byte_count];

        rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00B3] = 0x00;
        rom_bytes[0x00B4] = 0x00;
        rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
        rom_bytes[0x00BC] = 3;
        rom_bytes[0x00BD] = GbaCartridgeHeader::compute_checksum_from_rom_bytes(&rom_bytes).unwrap();

        rom_bytes
    }

    fn expected_open_bus_byte(local_address: u32) -> u8 {
        (((local_address >> 1) >> ((local_address & 0x1) * 8)) & 0xFF) as u8
    }
}
