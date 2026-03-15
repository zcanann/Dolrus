use common_errors::DolrusError;
use emulation_gba_io::{GBA_IO_REGISTER_KEYCNT_OFFSET, GbaIoRegisterBank};

use super::GbaInputController;

impl GbaInputController {
    pub fn write_mmio_halfword(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        register_offset: u16,
        value: u16,
    ) -> Result<u16, DolrusError> {
        match register_offset {
            GBA_IO_REGISTER_KEYCNT_OFFSET => self.write_key_control(register_bank, value),
            _ => Err(DolrusError::new(format!(
                "gba input MMIO dispatch does not handle register offset 0x{register_offset:04X}"
            ))),
        }
    }
}
