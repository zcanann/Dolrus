use common_errors::DolrusError;
use emulation_common_bus::BusDevice;
use emulation_gba_io::{
    GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET,
    GBA_IO_REGISTER_JOYSTAT_OFFSET, GbaIoRegisterBank,
};

use super::addressing::{io_local_address, normalize_bus_address, offset_address};
use super::{GBA_IO_END_ADDRESS, GBA_IO_START_ADDRESS, GBA_JOYBUS_RECEIVE_STATUS_MASK, GBA_JOYBUS_TRANSFER_PENDING_STATUS_MASK, GbaMemoryMap};

pub(super) fn touches_joybus_transmit_register_window(
    aligned_address: u32,
    byte_count: u32,
) -> bool {
    touches_register_window(
        aligned_address,
        byte_count,
        u32::from(GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET),
        u32::from(GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET) + 1,
    )
}

impl GbaMemoryMap {
    pub(super) fn load_aligned_bytes(
        &mut self,
        aligned_address: u32,
        byte_count: u32,
    ) -> Result<[u8; 4], DolrusError> {
        let aligned_address = normalize_bus_address(aligned_address);
        if touches_joybus_receive_register_window(aligned_address, byte_count) {
            return self.load_io_bytes_and_clear_joybus_receive_status(aligned_address, byte_count);
        }

        let mut loaded_bytes = [0; 4];
        for byte_index in 0..byte_count {
            loaded_bytes[byte_index as usize] = self.read_u8(offset_address(aligned_address, byte_index)?)?;
        }

        Ok(loaded_bytes)
    }

    pub(super) fn mark_joybus_transfer_pending(&mut self) -> Result<(), DolrusError> {
        self.with_io_register_bank_mut(mark_joybus_transfer_pending_register_status)
    }

    fn load_io_bytes_and_clear_joybus_receive_status(
        &mut self,
        aligned_address: u32,
        byte_count: u32,
    ) -> Result<[u8; 4], DolrusError> {
        let aligned_address = normalize_bus_address(aligned_address);
        let local_address = io_local_address(aligned_address)?;

        self.with_io_register_bank_mut(|register_bank| {
            let mut loaded_bytes = [0; 4];
            for byte_index in 0..byte_count {
                loaded_bytes[byte_index as usize] = register_bank.read_u8(local_address + byte_index)?;
            }

            clear_joybus_receive_status(register_bank)?;
            Ok(loaded_bytes)
        })
    }
}

pub(super) fn touches_joybus_receive_register_window(
    aligned_address: u32,
    byte_count: u32,
) -> bool {
    touches_register_window(
        aligned_address,
        byte_count,
        u32::from(GBA_IO_REGISTER_JOY_RECV_LO_OFFSET),
        u32::from(GBA_IO_REGISTER_JOY_RECV_HI_OFFSET) + 1,
    )
}

fn touches_register_window(
    aligned_address: u32,
    byte_count: u32,
    register_window_start: u32,
    register_window_end: u32,
) -> bool {
    let aligned_address = normalize_bus_address(aligned_address);
    let Some(local_address) = aligned_address.checked_sub(GBA_IO_START_ADDRESS) else {
        return false;
    };
    if aligned_address > GBA_IO_END_ADDRESS {
        return false;
    }

    let Some(access_end_address) = local_address.checked_add(byte_count.saturating_sub(1)) else {
        return false;
    };

    local_address <= register_window_end && access_end_address >= register_window_start
}

fn clear_joybus_receive_status(register_bank: &mut GbaIoRegisterBank) -> Result<(), DolrusError> {
    let joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?;
    register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET), joybus_status & !GBA_JOYBUS_RECEIVE_STATUS_MASK)
}

fn mark_joybus_transfer_pending_register_status(register_bank: &mut GbaIoRegisterBank) -> Result<(), DolrusError> {
    let joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?;
    register_bank.write_halfword(
        u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET),
        joybus_status | GBA_JOYBUS_TRANSFER_PENDING_STATUS_MASK,
    )
}
