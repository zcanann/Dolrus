use common_errors::DolrusError;
use emulation_gba_io::{GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GbaIoRegisterBank};

use super::GbaPpuController;

impl GbaPpuController {
    pub fn write_mmio_halfword(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        register_offset: u16,
        value: u16,
    ) -> Result<u16, DolrusError> {
        match register_offset {
            GBA_IO_REGISTER_DISPCNT_OFFSET => self
                .write_display_control(register_bank, value)
                .map(|display_control| display_control.raw_value()),
            GBA_IO_REGISTER_DISPSTAT_OFFSET => self
                .write_display_status(register_bank, value)
                .map(|display_status| display_status.raw_value()),
            _ => Err(DolrusError::new(format!(
                "gba PPU MMIO dispatch does not handle register offset 0x{register_offset:04X}"
            ))),
        }
    }
}
