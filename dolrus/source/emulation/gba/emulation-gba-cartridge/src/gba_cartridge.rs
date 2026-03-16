use common_errors::DolrusError;
use emulation_common_bus::BusDevice;

use crate::{GbaCartridgeHeader, GbaCartridgeSaveType};

pub const GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT: usize = 0x0200_0000;

const GBA_CLASSIC_NES_ROM_BYTE_COUNT: usize = 0x0010_0000;
const GBA_CLASSIC_NES_VISIBLE_ROM_BYTE_COUNT: usize = 0x0040_0000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaCartridge {
    detected_save_type: Option<GbaCartridgeSaveType>,
    header: Option<GbaCartridgeHeader>,
    rom_bytes: Vec<u8>,
    pristine_rom_byte_count: usize,
    visible_rom_byte_count: usize,
}

impl Default for GbaCartridge {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaCartridge {
    pub fn new() -> Self {
        Self {
            detected_save_type: None,
            header: None,
            rom_bytes: Vec::new(),
            pristine_rom_byte_count: 0,
            visible_rom_byte_count: 0,
        }
    }

    pub fn header(&self) -> Option<&GbaCartridgeHeader> {
        self.header.as_ref()
    }

    pub const fn detected_save_type(&self) -> Option<GbaCartridgeSaveType> {
        self.detected_save_type
    }

    pub const fn pristine_rom_byte_count(&self) -> usize {
        self.pristine_rom_byte_count
    }

    pub const fn visible_rom_byte_count(&self) -> usize {
        self.visible_rom_byte_count
    }

    pub fn rom_loaded(&self) -> bool {
        !self.rom_bytes.is_empty()
    }

    pub fn load_rom_bytes(
        &mut self,
        rom_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        if rom_bytes.is_empty() {
            return Err(DolrusError::new("gba cartridge ROM must contain at least one byte"));
        }

        if rom_bytes.len() > GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gba cartridge ROMs larger than {GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT} bytes are not supported by the current cartridge slice"
            )));
        }

        let parsed_header = GbaCartridgeHeader::from_rom_bytes(rom_bytes)?;
        let detected_save_type = GbaCartridgeSaveType::detect_from_rom_bytes(rom_bytes);
        let (normalized_rom_bytes, visible_rom_byte_count) = normalize_rom_bytes(rom_bytes);

        self.detected_save_type = detected_save_type;
        self.header = Some(parsed_header);
        self.rom_bytes = normalized_rom_bytes;
        self.pristine_rom_byte_count = rom_bytes.len();
        self.visible_rom_byte_count = visible_rom_byte_count;
        Ok(())
    }

    pub fn read_rom_u8(
        &self,
        local_address: u32,
    ) -> Result<u8, DolrusError> {
        let local_address_index = local_address as usize;
        if local_address_index >= GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gba cartridge local ROM address 0x{local_address:08X} is out of range"
            )));
        }

        if local_address_index < self.visible_rom_byte_count {
            return self
                .rom_bytes
                .get(local_address_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("gba cartridge local ROM address 0x{local_address:08X} is out of range")));
        }

        Ok(open_bus_byte(local_address))
    }
}

impl BusDevice for GbaCartridge {
    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        self.read_rom_u8(address)
    }

    fn write_u8(
        &mut self,
        address: u32,
        _value: u8,
    ) -> Result<(), DolrusError> {
        Err(DolrusError::new(format!("gba cartridge ROM is read-only at local address 0x{address:08X}")))
    }
}

fn normalize_rom_bytes(rom_bytes: &[u8]) -> (Vec<u8>, usize) {
    if rom_bytes.len() == GBA_CLASSIC_NES_ROM_BYTE_COUNT {
        // Classic NES cartridges expose a 1 MiB image as four mirrored megabytes.
        let mut normalized_rom_bytes = Vec::with_capacity(GBA_CLASSIC_NES_VISIBLE_ROM_BYTE_COUNT);
        for _mirror_index in 0..4 {
            normalized_rom_bytes.extend_from_slice(rom_bytes);
        }

        return (normalized_rom_bytes, GBA_CLASSIC_NES_VISIBLE_ROM_BYTE_COUNT);
    }

    (rom_bytes.to_vec(), rom_bytes.len())
}

fn open_bus_byte(local_address: u32) -> u8 {
    (((local_address >> 1) >> ((local_address & 0x1) * 8)) & 0xFF) as u8
}
