use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_io::GbaIoRegisterBank;

use super::mmio_addressing::{local_io_register_offset, next_halfword_address};

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_END_ADDRESS: u32 = 0x0400_FFFF;
const GBA_BUS_ADDRESS_MASK: u32 = 0x0FFF_FFFF;

pub(super) struct GbaMachineDmaSourceMemory<'memory, Memory: ?Sized> {
    register_bank: &'memory GbaIoRegisterBank,
    memory: &'memory mut Memory,
}

impl<'memory, Memory: ?Sized> GbaMachineDmaSourceMemory<'memory, Memory> {
    pub(super) fn new(
        register_bank: &'memory GbaIoRegisterBank,
        memory: &'memory mut Memory,
    ) -> Self {
        Self { register_bank, memory }
    }

    fn load_io(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        let aligned_address = normalize_bus_address(access_width.aligned_address(address));

        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(self.load_io_byte(aligned_address)?)),
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let loaded_value = u32::from(self.load_io_halfword(aligned_address)?);
                Ok(access_width.apply_load_rotation(address, loaded_value))
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let loaded_value = self.load_io_word(aligned_address)?;
                Ok(access_width.apply_load_rotation(address, loaded_value))
            }
        }
    }

    fn load_io_byte(
        &self,
        local_aligned_address: u32,
    ) -> Result<u8, DolrusError> {
        let halfword_address = local_aligned_address & !1;
        let halfword = self.load_io_halfword(halfword_address)?;
        Ok(if local_aligned_address & 1 == 0 {
            halfword as u8
        } else {
            (halfword >> 8) as u8
        })
    }

    fn load_io_halfword(
        &self,
        aligned_address: u32,
    ) -> Result<u16, DolrusError> {
        self.register_bank
            .read_halfword(u32::from(local_io_register_offset(aligned_address)?))
    }

    fn load_io_word(
        &self,
        aligned_address: u32,
    ) -> Result<u32, DolrusError> {
        let lower_halfword = u32::from(self.load_io_halfword(aligned_address)?);
        let upper_halfword = u32::from(self.load_io_halfword(next_halfword_address(aligned_address)?)?);

        Ok(lower_halfword | (upper_halfword << 16))
    }
}

impl<Memory> Arm7tdmiMemory for GbaMachineDmaSourceMemory<'_, Memory>
where
    Memory: Arm7tdmiMemory + ?Sized,
{
    fn load(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        if is_io_address(access_width.aligned_address(address)) {
            return self.load_io(address, access_width);
        }

        self.memory.load(address, access_width)
    }

    fn store(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.memory.store(address, access_width, value)
    }
}

fn normalize_bus_address(address: u32) -> u32 {
    address & GBA_BUS_ADDRESS_MASK
}

fn is_io_address(address: u32) -> bool {
    let address = normalize_bus_address(address);
    (GBA_IO_START_ADDRESS..=GBA_IO_END_ADDRESS).contains(&address)
}
