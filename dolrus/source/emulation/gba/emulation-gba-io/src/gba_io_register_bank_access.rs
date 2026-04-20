use common_errors::DolrusError;
use emulation_common_bus::BusDevice;

use crate::gba_io_register_bank::GbaIoRegisterBank;
use crate::{
    GBA_IO_ADDRESSABLE_WINDOW_BYTE_COUNT, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_INTERNAL_EXWAITCNT_HI_OFFSET,
    GBA_IO_INTERNAL_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET,
    GBA_IO_REGISTER_WINDOW_BYTE_COUNT,
};

const GBA_IO_REGION_NAME: &str = "gba io";

impl GbaIoRegisterBank {
    /// Mirrors an internally authoritative 16-bit device value into visible IO storage without
    /// reapplying CPU-facing write masks or bytewise dispatch.
    pub fn write_visible_readback_halfword(
        &mut self,
        local_address: u16,
        value: u16,
    ) {
        self.write_halfword_unchecked(local_address, value);
    }

    pub fn read_halfword(
        &self,
        local_address: u32,
    ) -> Result<u16, DolrusError> {
        let validated_local_address = checked_local_address(local_address)?;
        let _ = checked_local_address(next_local_address(local_address)?)?;

        Ok(self.read_local_halfword_fast(validated_local_address))
    }

    pub fn write_halfword(
        &mut self,
        local_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        let checked_local_address = checked_local_address(local_address)?;
        let _ = next_local_address(local_address)?;
        if self.write_hidden_local_halfword(checked_local_address, value) {
            return Ok(());
        }

        let [lower_byte, upper_byte] = value.to_le_bytes();
        self.write_u8(local_address, lower_byte)?;
        self.write_u8(next_local_address(local_address)?, upper_byte)
    }

    pub(crate) fn read_byte_unchecked(
        &self,
        local_address: u16,
    ) -> u8 {
        self.bytes[usize::from(local_address)]
    }

    pub(crate) fn read_halfword_unchecked(
        &self,
        local_address: u16,
    ) -> u16 {
        #[cfg(target_endian = "little")]
        {
            // IO registers are stored contiguously in little-endian host memory, so aligned MMIO
            // halfword reads can be serviced with one unaligned native load instead of rebuilding
            // the value from two byte reads on every hot-path access.
            unsafe {
                std::ptr::read_unaligned(
                    self.bytes
                        .as_ptr()
                        .add(usize::from(local_address))
                        .cast::<u16>(),
                )
            }
        }

        #[cfg(not(target_endian = "little"))]
        {
            let lower_byte = self.read_byte_unchecked(local_address);
            let upper_byte = self.read_byte_unchecked(local_address + 1);
            u16::from_le_bytes([lower_byte, upper_byte])
        }
    }

    pub(crate) fn write_byte_unchecked(
        &mut self,
        local_address: u16,
        value: u8,
    ) {
        let previous_value = self.bytes[usize::from(local_address)];
        self.bytes[usize::from(local_address)] = value;
        if previous_value != value && touches_interrupt_control_byte(local_address) {
            self.mark_interrupt_control_state_changed();
        }
        if local_address == GBA_IO_REGISTER_WAITCNT_OFFSET || local_address == GBA_IO_REGISTER_WAITCNT_OFFSET + 1 {
            self.refresh_waitstate_control_register();
        }
        if local_address == GBA_IO_INTERNAL_EXWAITCNT_HI_OFFSET + 1 {
            self.update_ewram_waitstate_cycles_from_internal_exwait_high_byte(value);
        }
    }

    pub(crate) fn write_halfword_unchecked(
        &mut self,
        local_address: u16,
        value: u16,
    ) {
        let [lower_byte, upper_byte] = value.to_le_bytes();
        self.write_byte_unchecked(local_address, lower_byte);
        self.write_byte_unchecked(local_address + 1, upper_byte);
    }
}

impl BusDevice for GbaIoRegisterBank {
    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        let local_address = checked_local_address(address)?;
        Ok(self.read_local_byte_fast(local_address))
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        let local_address = checked_local_address(address)?;
        self.write_hidden_aware_local_byte(local_address, value);
        Ok(())
    }
}

fn checked_local_address(address: u32) -> Result<u16, DolrusError> {
    if address as usize >= GBA_IO_ADDRESSABLE_WINDOW_BYTE_COUNT {
        return Err(out_of_range_error(address));
    }

    Ok(address as u16)
}

fn next_local_address(local_address: u32) -> Result<u32, DolrusError> {
    local_address
        .checked_add(1)
        .ok_or_else(|| out_of_range_error(local_address))
}

fn out_of_range_error(local_address: u32) -> DolrusError {
    DolrusError::new(format!("{GBA_IO_REGION_NAME} local address 0x{local_address:08X} is out of range"))
}

impl GbaIoRegisterBank {
    pub fn read_local_byte_fast(
        &self,
        local_address: u16,
    ) -> u8 {
        self.read_local_byte(local_address)
    }

    pub fn read_local_halfword_fast(
        &self,
        local_address: u16,
    ) -> u16 {
        if let Some(local_index) = visible_local_index(local_address) {
            if local_index + 1 < GBA_IO_REGISTER_WINDOW_BYTE_COUNT {
                return self.read_halfword_unchecked(local_address);
            }
        }
        if let Some(mirrored_local_address) = hidden_exwait_halfword_read_target(local_address) {
            return self.read_halfword_unchecked(mirrored_local_address);
        }

        u16::from_le_bytes([
            self.read_local_byte_fast(local_address),
            self.read_local_byte_fast(local_address + 1),
        ])
    }

    fn write_hidden_local_halfword(
        &mut self,
        local_address: u16,
        value: u16,
    ) -> bool {
        match local_address {
            GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET => true,
            GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET => {
                let [_lower_byte, upper_byte] = value.to_le_bytes();
                self.write_local_byte(GBA_IO_INTERNAL_EXWAITCNT_HI_OFFSET + 1, upper_byte);
                true
            }
            _ => false,
        }
    }

    fn read_local_byte(
        &self,
        local_address: u16,
    ) -> u8 {
        if let Some(local_index) = visible_local_index(local_address) {
            return self.bytes[local_index];
        }

        hidden_exwait_read_target(local_address)
            .map(|mirrored_local_address| self.read_byte_unchecked(mirrored_local_address))
            .unwrap_or(0)
    }

    fn write_hidden_aware_local_byte(
        &mut self,
        local_address: u16,
        value: u8,
    ) {
        if visible_local_index(local_address).is_some() {
            self.write_local_byte(local_address, value);
        }
    }
}

fn visible_local_index(local_address: u16) -> Option<usize> {
    let local_index = usize::from(local_address);
    (local_index < GBA_IO_REGISTER_WINDOW_BYTE_COUNT).then_some(local_index)
}

fn hidden_exwait_read_target(local_address: u16) -> Option<u16> {
    match local_address {
        GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET => Some(GBA_IO_INTERNAL_EXWAITCNT_LO_OFFSET),
        local_address if local_address == GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET + 1 => Some(GBA_IO_INTERNAL_EXWAITCNT_LO_OFFSET + 1),
        GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET => Some(GBA_IO_INTERNAL_EXWAITCNT_HI_OFFSET),
        local_address if local_address == GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET + 1 => Some(GBA_IO_INTERNAL_EXWAITCNT_HI_OFFSET + 1),
        _ => None,
    }
}

fn hidden_exwait_halfword_read_target(local_address: u16) -> Option<u16> {
    match local_address {
        GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET => Some(GBA_IO_INTERNAL_EXWAITCNT_LO_OFFSET),
        GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET => Some(GBA_IO_INTERNAL_EXWAITCNT_HI_OFFSET),
        _ => None,
    }
}

const fn touches_interrupt_control_byte(local_address: u16) -> bool {
    local_address == GBA_IO_REGISTER_IE_OFFSET
        || local_address == GBA_IO_REGISTER_IE_OFFSET + 1
        || local_address == GBA_IO_REGISTER_IF_OFFSET
        || local_address == GBA_IO_REGISTER_IF_OFFSET + 1
        || local_address == GBA_IO_REGISTER_IME_OFFSET
        || local_address == GBA_IO_REGISTER_IME_OFFSET + 1
}
