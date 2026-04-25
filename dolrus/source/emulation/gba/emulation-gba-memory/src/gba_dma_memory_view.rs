use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_common_bus::{BusDevice, BusDeviceHandle, DetachedMappedBusView};
use emulation_gba_io::GbaDisplayControl;

use crate::gba_detached_memory::GbaDetachedMemory;
use crate::gba_memory_device::GbaMemoryDevice;
use crate::gba_vram_access_policy;

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_END_ADDRESS: u32 = 0x0400_FFFF;
const GBA_BIOS_END_ADDRESS: u32 = 0x0000_3FFF;
const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_GAME_PAK_ROM2_EX_START_ADDRESS: u32 = 0x0D00_0000;
const GBA_GAME_PAK_ROM2_EX_END_ADDRESS: u32 = 0x0DFF_FFFF;
const GBA_GAME_PAK_SAVE_START_ADDRESS: u32 = 0x0E00_0000;
const GBA_GAME_PAK_SAVE_END_ADDRESS: u32 = 0x0FFF_FFFF;
const GBA_VRAM_START_ADDRESS: u32 = 0x0600_0000;
const GBA_VRAM_END_ADDRESS: u32 = 0x06FF_FFFF;
const GBA_BUS_ADDRESS_MASK: u32 = 0x0FFF_FFFF;

pub(crate) struct GbaDmaMemoryView<'memory> {
    cartridge_handle: BusDeviceHandle,
    detached_bus: DetachedMappedBusView<'memory, GbaMemoryDevice>,
    display_control: GbaDisplayControl,
}

impl<'memory> GbaDmaMemoryView<'memory> {
    pub(crate) fn new(
        detached_bus: DetachedMappedBusView<'memory, GbaMemoryDevice>,
        cartridge_handle: BusDeviceHandle,
        display_control: GbaDisplayControl,
    ) -> Self {
        Self {
            cartridge_handle,
            detached_bus,
            display_control,
        }
    }

    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        let address = normalize_bus_address(address);
        if is_io_address(address) {
            return Err(detached_io_access_error(address));
        }
        if is_vram_address(address) && gba_vram_access_policy::vram_reads_as_zero(address, self.display_control)? {
            return Ok(0);
        }
        if is_unmapped_low_memory_address(address) {
            return Ok(0);
        }

        self.detached_bus.read_u8(address)
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        let address = normalize_bus_address(address);
        if is_io_address(address) {
            return Err(detached_io_access_error(address));
        }
        if is_bios_address(address) || is_unmapped_low_memory_address(address) {
            return Ok(());
        }

        self.detached_bus.write_u8(address, value)
    }

    fn load_halfword_aligned(
        &mut self,
        aligned_address: u32,
    ) -> Result<u16, DolrusError> {
        let aligned_address = normalize_bus_address(aligned_address);
        if let Some(eeprom_value) = self.load_game_pak_rom2_eeprom_halfword(aligned_address)? {
            return Ok(eeprom_value);
        }

        let lower_byte = self.read_u8(aligned_address)?;
        let upper_byte = self.read_u8(offset_address(aligned_address, 1)?)?;

        Ok(u16::from_le_bytes([lower_byte, upper_byte]))
    }

    fn load_word_aligned(
        &self,
        aligned_address: u32,
    ) -> Result<u32, DolrusError> {
        let aligned_address = normalize_bus_address(aligned_address);
        let byte_0 = self.read_u8(aligned_address)?;
        let byte_1 = self.read_u8(offset_address(aligned_address, 1)?)?;
        let byte_2 = self.read_u8(offset_address(aligned_address, 2)?)?;
        let byte_3 = self.read_u8(offset_address(aligned_address, 3)?)?;

        Ok(u32::from_le_bytes([byte_0, byte_1, byte_2, byte_3]))
    }

    fn load_game_pak_save_value(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        let address = normalize_bus_address(address);
        let loaded_byte = u32::from(self.read_u8(address)?);

        Ok(match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => loaded_byte,
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let duplicated_value = loaded_byte | (loaded_byte << 8);
                access_width.apply_load_rotation(address, duplicated_value)
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let duplicated_value = loaded_byte | (loaded_byte << 8) | (loaded_byte << 16) | (loaded_byte << 24);
                access_width.apply_load_rotation(address, duplicated_value)
            }
        })
    }

    fn store_halfword_aligned(
        &mut self,
        aligned_address: u32,
        value: u16,
        remaining_transfer_unit_count: u32,
    ) -> Result<(), DolrusError> {
        let aligned_address = normalize_bus_address(aligned_address);
        if self.store_game_pak_rom2_eeprom_halfword(aligned_address, value, remaining_transfer_unit_count)? {
            return Ok(());
        }

        if is_vram_address(aligned_address) && !gba_vram_access_policy::vram_aligned_store_is_writable(aligned_address, self.display_control)? {
            return Ok(());
        }

        let [lower_byte, upper_byte] = value.to_le_bytes();
        self.write_u8(aligned_address, lower_byte)?;
        self.write_u8(offset_address(aligned_address, 1)?, upper_byte)
    }

    fn store_word_aligned(
        &mut self,
        aligned_address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        let aligned_address = normalize_bus_address(aligned_address);
        if is_vram_address(aligned_address) && !gba_vram_access_policy::vram_aligned_store_is_writable(aligned_address, self.display_control)? {
            return Ok(());
        }

        let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
        self.write_u8(aligned_address, byte_0)?;
        self.write_u8(offset_address(aligned_address, 1)?, byte_1)?;
        self.write_u8(offset_address(aligned_address, 2)?, byte_2)?;
        self.write_u8(offset_address(aligned_address, 3)?, byte_3)
    }

    fn store_game_pak_save_value(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        let address = normalize_bus_address(address);
        let stored_byte = match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => value as u8,
            Arm7tdmiMemoryAccessWidth::Halfword => ((value >> (8 * (address & 0x1))) & 0xFF) as u8,
            Arm7tdmiMemoryAccessWidth::Word => ((value >> (8 * (address & 0x3))) & 0xFF) as u8,
        };

        self.write_u8(address, stored_byte)
    }

    fn cartridge_mut(&mut self) -> Result<&mut emulation_gba_cartridge::GbaCartridge, DolrusError> {
        self.detached_bus
            .device_mut(self.cartridge_handle)
            .and_then(GbaMemoryDevice::as_cartridge_mut)
            .ok_or_else(|| DolrusError::new("gba cartridge handle is missing from the detached DMA memory view"))
    }

    fn load_game_pak_rom2_eeprom_halfword(
        &mut self,
        aligned_address: u32,
    ) -> Result<Option<u16>, DolrusError> {
        let aligned_address = normalize_bus_address(aligned_address);
        if !is_game_pak_rom2_ex_address(aligned_address) {
            return Ok(None);
        }

        let cartridge = self.cartridge_mut()?;
        Ok(cartridge.read_eeprom_halfword())
    }

    fn store_game_pak_rom2_eeprom_halfword(
        &mut self,
        aligned_address: u32,
        value: u16,
        remaining_transfer_unit_count: u32,
    ) -> Result<bool, DolrusError> {
        let aligned_address = normalize_bus_address(aligned_address);
        if !is_game_pak_rom2_ex_address(aligned_address) {
            return Ok(false);
        }

        let cartridge = self.cartridge_mut()?;
        Ok(cartridge.write_eeprom_halfword(value, remaining_transfer_unit_count))
    }
}

impl Arm7tdmiMemory for GbaDmaMemoryView<'_> {
    fn load(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        if is_game_pak_save_address(address) {
            return self.load_game_pak_save_value(address, access_width);
        }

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
        if is_game_pak_save_address(address) {
            return self.store_game_pak_save_value(address, access_width, value);
        }

        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => self.write_u8(address, value as u8),
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let aligned_address = access_width.aligned_address(address);
                self.store_halfword_aligned(aligned_address, value as u16, 1)
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let aligned_address = access_width.aligned_address(address);
                self.store_word_aligned(aligned_address, value)
            }
        }
    }
}

impl GbaDetachedMemory for GbaDmaMemoryView<'_> {
    fn store_dma(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
        remaining_transfer_unit_count: u32,
    ) -> Result<(), DolrusError> {
        if is_game_pak_save_address(address) {
            return self.store_game_pak_save_value(address, access_width, value);
        }

        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => self.write_u8(address, value as u8),
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let aligned_address = access_width.aligned_address(address);
                self.store_halfword_aligned(aligned_address, value as u16, remaining_transfer_unit_count)
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let aligned_address = access_width.aligned_address(address);
                self.store_word_aligned(aligned_address, value)
            }
        }
    }
}

fn detached_io_access_error(address: u32) -> DolrusError {
    DolrusError::new(format!(
        "gba dma memory view cannot access detached IO address 0x{address:08X}; device-aware MMIO dispatch is required"
    ))
}

fn is_io_address(address: u32) -> bool {
    (GBA_IO_START_ADDRESS..=GBA_IO_END_ADDRESS).contains(&address)
}

const fn is_bios_address(address: u32) -> bool {
    address <= GBA_BIOS_END_ADDRESS
}

const fn is_unmapped_low_memory_address(address: u32) -> bool {
    address > GBA_BIOS_END_ADDRESS && address < GBA_EWRAM_START_ADDRESS
}

fn is_game_pak_save_address(address: u32) -> bool {
    (GBA_GAME_PAK_SAVE_START_ADDRESS..=GBA_GAME_PAK_SAVE_END_ADDRESS).contains(&address)
}

fn is_game_pak_rom2_ex_address(address: u32) -> bool {
    (GBA_GAME_PAK_ROM2_EX_START_ADDRESS..=GBA_GAME_PAK_ROM2_EX_END_ADDRESS).contains(&address)
}

fn is_vram_address(address: u32) -> bool {
    (GBA_VRAM_START_ADDRESS..=GBA_VRAM_END_ADDRESS).contains(&address)
}

fn offset_address(
    base_address: u32,
    offset: u32,
) -> Result<u32, DolrusError> {
    base_address
        .checked_add(offset)
        .ok_or_else(|| DolrusError::new(format!("GBA memory address 0x{base_address:08X} overflowed by 0x{offset:08X}")))
}

const fn normalize_bus_address(address: u32) -> u32 {
    address & GBA_BUS_ADDRESS_MASK
}
