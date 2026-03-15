use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_io::{
    GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET,
    GBA_IO_REGISTER_JOYCNT_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET, GBA_IO_REGISTER_SIODATA8_OFFSET,
    GBA_IO_REGISTER_SIODATA32_HI_OFFSET, GBA_IO_REGISTER_SIODATA32_LO_OFFSET,
};
use emulation_gba_memory::GbaMemoryMap;
use emulation_gba_serial::GbaSerialController;

use super::GbaMachine;

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;

struct GbaMachineArm7tdmiMemoryView<'machine> {
    memory_map: &'machine mut GbaMemoryMap,
    serial_controller: &'machine mut GbaSerialController,
}

impl GbaMachine {
    pub fn with_arm7tdmi_memory<ResultValue>(
        &mut self,
        callback: impl FnOnce(&mut dyn Arm7tdmiMemory) -> Result<ResultValue, DolrusError>,
    ) -> Result<ResultValue, DolrusError> {
        let mut memory_view = GbaMachineArm7tdmiMemoryView {
            memory_map: &mut self.memory_map,
            serial_controller: &mut self.serial_controller,
        };

        callback(&mut memory_view)
    }
}

impl Arm7tdmiMemory for GbaMachineArm7tdmiMemoryView<'_> {
    fn load(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        self.memory_map.load(address, access_width)
    }

    fn store(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => self.store_byte(address, value as u8),
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let aligned_address = access_width.aligned_address(address);
                self.store_halfword(aligned_address, value as u16)
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let aligned_address = access_width.aligned_address(address);
                let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
                self.store_halfword(aligned_address, u16::from_le_bytes([byte_0, byte_1]))?;
                self.store_halfword(next_halfword_address(aligned_address)?, u16::from_le_bytes([byte_2, byte_3]))
            }
        }
    }
}

impl GbaMachineArm7tdmiMemoryView<'_> {
    fn store_byte(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        let aligned_halfword_address = address & !1;
        if !is_serial_mmio_halfword(aligned_halfword_address) {
            return self
                .memory_map
                .store(address, Arm7tdmiMemoryAccessWidth::Byte, u32::from(value));
        }

        let current_halfword = self.read_io_halfword(aligned_halfword_address)?;
        let next_halfword = if address & 0x1 == 0 {
            (current_halfword & 0xFF00) | u16::from(value)
        } else {
            (current_halfword & 0x00FF) | (u16::from(value) << 8)
        };
        self.route_serial_mmio_halfword_store(aligned_halfword_address, next_halfword)
    }

    fn store_halfword(
        &mut self,
        aligned_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        if is_serial_mmio_halfword(aligned_address) {
            return self.route_serial_mmio_halfword_store(aligned_address, value);
        }

        self.memory_map
            .store(aligned_address, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(value))
    }

    fn route_serial_mmio_halfword_store(
        &mut self,
        aligned_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        let register_offset = local_io_register_offset(aligned_address)?;
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            self.serial_controller
                .write_mmio_halfword(register_bank, register_offset, value)
                .map(|_| ())
        })
    }

    fn read_io_halfword(
        &self,
        aligned_address: u32,
    ) -> Result<u16, DolrusError> {
        let register_offset = local_io_register_offset(aligned_address)?;
        self.memory_map
            .with_io_register_bank(|register_bank| register_bank.read_halfword(u32::from(register_offset)))
    }
}

fn local_io_register_offset(address: u32) -> Result<u16, DolrusError> {
    address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())
        .ok_or_else(|| DolrusError::new(format!("GBA IO address 0x{address:08X} is outside the 16-bit register window")))
}

fn is_serial_mmio_halfword(address: u32) -> bool {
    let Some(register_offset) = address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())
    else {
        return false;
    };

    matches!(
        register_offset,
        GBA_IO_REGISTER_RCNT_OFFSET
            | GBA_IO_REGISTER_SIOCNT_OFFSET
            | GBA_IO_REGISTER_SIODATA8_OFFSET
            | GBA_IO_REGISTER_SIODATA32_LO_OFFSET
            | GBA_IO_REGISTER_SIODATA32_HI_OFFSET
            | GBA_IO_REGISTER_JOYCNT_OFFSET
            | GBA_IO_REGISTER_JOYSTAT_OFFSET
            | GBA_IO_REGISTER_JOY_RECV_LO_OFFSET
            | GBA_IO_REGISTER_JOY_RECV_HI_OFFSET
            | GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET
            | GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET
    )
}

fn next_halfword_address(aligned_address: u32) -> Result<u32, DolrusError> {
    aligned_address.checked_add(2).ok_or_else(|| {
        DolrusError::new(format!(
            "GBA halfword address 0x{aligned_address:08X} overflowed when advancing to the next halfword"
        ))
    })
}
