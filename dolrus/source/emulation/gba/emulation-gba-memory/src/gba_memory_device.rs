use common_errors::DolrusError;
use emulation_common_bus::BusDevice;
use emulation_gba_cartridge::GbaCartridge;
use emulation_gba_io::GbaIoRegisterBank;

use crate::gba_memory_region::GbaMemoryRegion;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GbaMemoryDevice {
    IoRegisterBank(GbaIoRegisterBank),
    Cartridge(GbaCartridge),
    MemoryRegion(GbaMemoryRegion),
}

impl GbaMemoryDevice {
    pub fn as_cartridge(&self) -> Option<&GbaCartridge> {
        match self {
            Self::Cartridge(cartridge) => Some(cartridge),
            Self::IoRegisterBank(_) | Self::MemoryRegion(_) => None,
        }
    }

    pub fn as_cartridge_mut(&mut self) -> Option<&mut GbaCartridge> {
        match self {
            Self::Cartridge(cartridge) => Some(cartridge),
            Self::IoRegisterBank(_) | Self::MemoryRegion(_) => None,
        }
    }

    pub fn as_io_register_bank(&self) -> Option<&GbaIoRegisterBank> {
        match self {
            Self::Cartridge(_) => None,
            Self::IoRegisterBank(io_register_bank) => Some(io_register_bank),
            Self::MemoryRegion(_) => None,
        }
    }

    pub fn as_io_register_bank_mut(&mut self) -> Option<&mut GbaIoRegisterBank> {
        match self {
            Self::Cartridge(_) => None,
            Self::IoRegisterBank(io_register_bank) => Some(io_register_bank),
            Self::MemoryRegion(_) => None,
        }
    }

    pub fn as_memory_region_mut(&mut self) -> Option<&mut GbaMemoryRegion> {
        match self {
            Self::Cartridge(_) | Self::IoRegisterBank(_) => None,
            Self::MemoryRegion(memory_region) => Some(memory_region),
        }
    }
}

impl BusDevice for GbaMemoryDevice {
    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        match self {
            Self::Cartridge(cartridge) => cartridge.read_u8(address),
            Self::IoRegisterBank(io_register_bank) => io_register_bank.read_u8(address),
            Self::MemoryRegion(memory_region) => memory_region.read_u8(address),
        }
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        match self {
            Self::Cartridge(cartridge) => cartridge.write_u8(address, value),
            Self::IoRegisterBank(io_register_bank) => io_register_bank.write_u8(address, value),
            Self::MemoryRegion(memory_region) => memory_region.write_u8(address, value),
        }
    }
}
