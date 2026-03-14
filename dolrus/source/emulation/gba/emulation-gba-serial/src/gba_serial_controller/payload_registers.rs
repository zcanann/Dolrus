use common_errors::DolrusError;
use emulation_gba_io::{
    GBA_IO_REGISTER_SIODATA8_OFFSET, GBA_IO_REGISTER_SIODATA32_HI_OFFSET, GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SIOMLT_SEND_OFFSET,
    GbaIoRegisterBank,
};

use super::{
    GbaSerialController,
    serial_words::{read_serial_word, write_serial_word},
};

impl GbaSerialController {
    pub fn write_multiplayer_send_data(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        send_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMLT_SEND_OFFSET), send_value)?;
        Ok(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOMLT_SEND_OFFSET))?)
    }

    pub fn write_normal_8_data(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        send_value: u8,
    ) -> Result<u8, DolrusError> {
        if self.current_mode == crate::GbaSerialMode::Uart {
            self.uart_activity_pending = true;
        }
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIODATA8_OFFSET), u16::from(send_value))?;
        Ok(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIODATA8_OFFSET))? as u8)
    }

    pub fn write_normal_32_data(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        send_value: u32,
    ) -> Result<u32, DolrusError> {
        write_serial_word(
            register_bank,
            GBA_IO_REGISTER_SIODATA32_LO_OFFSET,
            GBA_IO_REGISTER_SIODATA32_HI_OFFSET,
            send_value,
        )?;
        read_serial_word(register_bank, GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SIODATA32_HI_OFFSET)
    }
}
