use common_errors::DolrusError;
use emulation_common_bus::BusDevice;
use emulation_gba_cartridge::GbaCartridge;
use emulation_gba_firmware::GbaFirmware;
use emulation_gba_io::GbaIoRegisterBank;

use crate::gba_memory_region::GbaMemoryRegion;
use crate::gba_video_ram::GbaVideoRam;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GbaMemoryDevice {
    Firmware(GbaFirmware),
    IoRegisterBank(GbaIoRegisterBank),
    Cartridge(GbaCartridge),
    MemoryRegion(GbaMemoryRegion),
    VideoRam(GbaVideoRam),
}

impl GbaMemoryDevice {
    pub(crate) fn as_memory_region(&self) -> Option<&GbaMemoryRegion> {
        match self {
            Self::MemoryRegion(memory_region) => Some(memory_region),
            Self::Firmware(_) | Self::IoRegisterBank(_) | Self::Cartridge(_) | Self::VideoRam(_) => None,
        }
    }

    pub(crate) fn as_memory_region_mut(&mut self) -> Option<&mut GbaMemoryRegion> {
        match self {
            Self::MemoryRegion(memory_region) => Some(memory_region),
            Self::Firmware(_) | Self::IoRegisterBank(_) | Self::Cartridge(_) | Self::VideoRam(_) => None,
        }
    }

    pub(crate) fn as_cartridge(&self) -> Option<&GbaCartridge> {
        match self {
            Self::Cartridge(cartridge) => Some(cartridge),
            Self::Firmware(_) | Self::IoRegisterBank(_) | Self::MemoryRegion(_) | Self::VideoRam(_) => None,
        }
    }

    pub(crate) fn as_cartridge_mut(&mut self) -> Option<&mut GbaCartridge> {
        match self {
            Self::Firmware(_) | Self::IoRegisterBank(_) | Self::VideoRam(_) => None,
            Self::Cartridge(cartridge) => Some(cartridge),
            Self::MemoryRegion(_) => None,
        }
    }

    pub(crate) fn as_firmware(&self) -> Option<&GbaFirmware> {
        match self {
            Self::Firmware(firmware) => Some(firmware),
            Self::IoRegisterBank(_) | Self::Cartridge(_) | Self::MemoryRegion(_) | Self::VideoRam(_) => None,
        }
    }

    pub(crate) fn as_firmware_mut(&mut self) -> Option<&mut GbaFirmware> {
        match self {
            Self::Firmware(firmware) => Some(firmware),
            Self::IoRegisterBank(_) | Self::Cartridge(_) | Self::MemoryRegion(_) | Self::VideoRam(_) => None,
        }
    }

    pub(crate) fn as_io_register_bank(&self) -> Option<&GbaIoRegisterBank> {
        match self {
            Self::Firmware(_) | Self::Cartridge(_) | Self::MemoryRegion(_) | Self::VideoRam(_) => None,
            Self::IoRegisterBank(io_register_bank) => Some(io_register_bank),
        }
    }

    pub(crate) fn as_io_register_bank_mut(&mut self) -> Option<&mut GbaIoRegisterBank> {
        match self {
            Self::Firmware(_) | Self::Cartridge(_) | Self::MemoryRegion(_) | Self::VideoRam(_) => None,
            Self::IoRegisterBank(io_register_bank) => Some(io_register_bank),
        }
    }

    pub(crate) fn as_video_ram(&self) -> Option<&GbaVideoRam> {
        match self {
            Self::VideoRam(video_ram) => Some(video_ram),
            Self::Firmware(_) | Self::IoRegisterBank(_) | Self::Cartridge(_) | Self::MemoryRegion(_) => None,
        }
    }

    pub(crate) fn as_video_ram_mut(&mut self) -> Option<&mut GbaVideoRam> {
        match self {
            Self::VideoRam(video_ram) => Some(video_ram),
            Self::Firmware(_) | Self::IoRegisterBank(_) | Self::Cartridge(_) | Self::MemoryRegion(_) => None,
        }
    }
}

impl BusDevice for GbaMemoryDevice {
    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        match self {
            Self::Firmware(firmware) => firmware.read_u8(address),
            Self::Cartridge(cartridge) => cartridge.read_u8(address),
            Self::IoRegisterBank(io_register_bank) => io_register_bank.read_u8(address),
            Self::MemoryRegion(memory_region) => memory_region.read_u8(address),
            Self::VideoRam(video_ram) => video_ram.read_u8(address),
        }
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        match self {
            Self::Firmware(firmware) => firmware.write_u8(address, value),
            Self::Cartridge(cartridge) => cartridge.write_u8(address, value),
            Self::IoRegisterBank(io_register_bank) => io_register_bank.write_u8(address, value),
            Self::MemoryRegion(memory_region) => memory_region.write_u8(address, value),
            Self::VideoRam(video_ram) => video_ram.write_u8(address, value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GbaMemoryDevice;

    #[test]
    fn memory_device_stays_small_enough_for_bus_insertion() {
        assert!(std::mem::size_of::<GbaMemoryDevice>() <= 512);
    }
}
