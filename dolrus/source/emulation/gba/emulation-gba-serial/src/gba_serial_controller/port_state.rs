use common_errors::DolrusError;
use emulation_gba_io::{
    GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET,
    GBA_IO_REGISTER_JOYCNT_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET, GBA_IO_REGISTER_SIODATA8_OFFSET, GBA_IO_REGISTER_SIODATA32_HI_OFFSET,
    GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SIOMLT_SEND_OFFSET, GBA_IO_REGISTER_SIOMULTI0_OFFSET, GBA_IO_REGISTER_SIOMULTI1_OFFSET,
    GBA_IO_REGISTER_SIOMULTI2_OFFSET, GBA_IO_REGISTER_SIOMULTI3_OFFSET, GbaIoRegisterBank,
};

use crate::{GbaSerialControl, GbaSerialMode, GbaSerialPortState, GbaSerialTransferRequest};

use super::{GbaSerialController, serial_words::read_serial_word};

impl GbaSerialController {
    pub fn port_state(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaSerialPortState, DolrusError> {
        let serial_control = GbaSerialControl::new(register_bank.serial_control());
        let joybus_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET))?;
        let joybus_receive_data = read_serial_word(register_bank, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, GBA_IO_REGISTER_JOY_RECV_HI_OFFSET)?;
        let joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?;
        let joybus_transmit_data = read_serial_word(register_bank, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET)?;
        let multiplayer_receive_data = [
            register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET))?,
            register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET))?,
            register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET))?,
            register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET))?,
        ];
        let multiplayer_send_data = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOMLT_SEND_OFFSET))?;
        let normal_8_data = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIODATA8_OFFSET))? as u8;
        let normal_32_data = read_serial_word(register_bank, GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SIODATA32_HI_OFFSET)?;
        let configured_transfer_cycle_count = self.transfer_cycle_count(register_bank)?;

        Ok(GbaSerialPortState::new(
            self.connected_device_count,
            self.gpio_activity_pending,
            joybus_control,
            joybus_receive_data,
            joybus_status,
            joybus_transmit_data,
            self.current_mode,
            self.multiplayer_device_id,
            serial_control.multiplayer_ready(),
            multiplayer_receive_data,
            multiplayer_send_data,
            normal_8_data,
            normal_32_data,
            self.active_transfer_generation,
            self.remaining_transfer_cycle_count,
            configured_transfer_cycle_count,
            self.active_transfer_cycle_count
                .or(configured_transfer_cycle_count),
            self.uart_activity_pending,
        ))
    }

    pub fn active_transfer(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<Option<GbaSerialTransferRequest>, DolrusError> {
        let (remaining_cycle_count, total_cycle_count) = match (self.remaining_transfer_cycle_count, self.active_transfer_cycle_count) {
            (Some(remaining_cycle_count), Some(total_cycle_count)) => (remaining_cycle_count, total_cycle_count),
            _ => return Ok(None),
        };

        let active_transfer = match self.current_mode {
            GbaSerialMode::Multiplayer => GbaSerialTransferRequest::Multiplayer {
                connected_device_count: self.connected_device_count,
                device_id: self.multiplayer_device_id,
                send_data: register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOMLT_SEND_OFFSET))?,
                remaining_cycle_count,
                total_cycle_count,
            },
            GbaSerialMode::Normal8 => GbaSerialTransferRequest::Normal8 {
                send_data: register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIODATA8_OFFSET))? as u8,
                remaining_cycle_count,
                total_cycle_count,
            },
            GbaSerialMode::Normal32 => GbaSerialTransferRequest::Normal32 {
                send_data: read_serial_word(register_bank, GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SIODATA32_HI_OFFSET)?,
                remaining_cycle_count,
                total_cycle_count,
            },
            GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => return Ok(None),
        };

        Ok(Some(active_transfer))
    }
}
