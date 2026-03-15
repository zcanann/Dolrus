use common_errors::DolrusError;
use emulation_gba_io::{
    GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET,
    GBA_IO_REGISTER_JOYCNT_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET, GBA_IO_REGISTER_SIODATA8_OFFSET,
    GBA_IO_REGISTER_SIODATA32_HI_OFFSET, GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SIOMLT_SEND_OFFSET, GbaIoRegisterBank,
};

use crate::GbaSerialMode;

use super::{
    GBA_JOYBUS_CONTROL_ACTIVITY_MASK, GBA_JOYBUS_CONTROL_IRQ_ENABLE_MASK, GBA_JOYBUS_STATUS_TRANSFER_PENDING_MASK, GBA_JOYBUS_STATUS_WRITABLE_MASK,
    GbaSerialController, serial_words::read_serial_word,
};

impl GbaSerialController {
    pub fn write_mmio_halfword(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        register_offset: u16,
        value: u16,
    ) -> Result<u16, DolrusError> {
        match register_offset {
            GBA_IO_REGISTER_RCNT_OFFSET => self.write_mode_control(register_bank, value),
            GBA_IO_REGISTER_SIOCNT_OFFSET => self.write_serial_control(register_bank, value),
            GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET | GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET => {
                mark_joybus_transfer_pending(register_bank)?;
                self.write_mode_routed_register_halfword(register_bank, register_offset, value)
            }
            GBA_IO_REGISTER_SIODATA8_OFFSET
            | GBA_IO_REGISTER_SIODATA32_LO_OFFSET
            | GBA_IO_REGISTER_SIODATA32_HI_OFFSET
            | GBA_IO_REGISTER_JOYCNT_OFFSET
            | GBA_IO_REGISTER_JOYSTAT_OFFSET
            | GBA_IO_REGISTER_JOY_RECV_LO_OFFSET
            | GBA_IO_REGISTER_JOY_RECV_HI_OFFSET => self.write_mode_routed_register_halfword(register_bank, register_offset, value),
            _ => Err(DolrusError::new(format!(
                "gba serial MMIO dispatch does not handle register offset 0x{register_offset:04X}"
            ))),
        }
    }

    fn write_mode_routed_register_halfword(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        register_offset: u16,
        value: u16,
    ) -> Result<u16, DolrusError> {
        match self.current_mode {
            GbaSerialMode::JoyBus => match register_offset {
                GBA_IO_REGISTER_SIODATA8_OFFSET => {
                    self.write_normal_8_data(register_bank, value as u8)?;
                }
                GBA_IO_REGISTER_JOYCNT_OFFSET => {
                    write_joy_control_masked(register_bank, value)?;
                }
                GBA_IO_REGISTER_JOYSTAT_OFFSET => {
                    write_joybus_status_masked(register_bank, value)?;
                }
                GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET | GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET => {
                    write_joybus_transmit_halfword(self, register_bank, register_offset, value)?;
                }
                GBA_IO_REGISTER_SIODATA32_LO_OFFSET
                | GBA_IO_REGISTER_SIODATA32_HI_OFFSET
                | GBA_IO_REGISTER_JOY_RECV_LO_OFFSET
                | GBA_IO_REGISTER_JOY_RECV_HI_OFFSET => {}
                _ => unreachable!("serial MMIO dispatch should only route serial register offsets"),
            },
            GbaSerialMode::Normal8 => match register_offset {
                GBA_IO_REGISTER_SIODATA8_OFFSET => {
                    self.write_normal_8_data(register_bank, value as u8)?;
                }
                GBA_IO_REGISTER_JOYCNT_OFFSET => {
                    write_joy_control_masked(register_bank, value)?;
                }
                GBA_IO_REGISTER_SIODATA32_LO_OFFSET
                | GBA_IO_REGISTER_SIODATA32_HI_OFFSET
                | GBA_IO_REGISTER_JOYSTAT_OFFSET
                | GBA_IO_REGISTER_JOY_RECV_LO_OFFSET
                | GBA_IO_REGISTER_JOY_RECV_HI_OFFSET
                | GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET
                | GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET => {}
                _ => unreachable!("serial MMIO dispatch should only route serial register offsets"),
            },
            GbaSerialMode::Normal32 => match register_offset {
                GBA_IO_REGISTER_SIODATA8_OFFSET => {
                    self.write_normal_8_data(register_bank, value as u8)?;
                }
                GBA_IO_REGISTER_SIODATA32_LO_OFFSET | GBA_IO_REGISTER_SIODATA32_HI_OFFSET => {
                    write_normal_32_halfword(self, register_bank, register_offset, value)?;
                }
                GBA_IO_REGISTER_JOYCNT_OFFSET => {
                    write_joy_control_masked(register_bank, value)?;
                }
                GBA_IO_REGISTER_JOYSTAT_OFFSET
                | GBA_IO_REGISTER_JOY_RECV_LO_OFFSET
                | GBA_IO_REGISTER_JOY_RECV_HI_OFFSET
                | GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET
                | GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET => {}
                _ => unreachable!("serial MMIO dispatch should only route serial register offsets"),
            },
            GbaSerialMode::Multiplayer => match register_offset {
                GBA_IO_REGISTER_SIOMLT_SEND_OFFSET => {
                    self.write_multiplayer_send_data(register_bank, value)?;
                }
                GBA_IO_REGISTER_JOYCNT_OFFSET => {
                    write_joy_control_masked(register_bank, value)?;
                }
                GBA_IO_REGISTER_SIODATA32_LO_OFFSET
                | GBA_IO_REGISTER_SIODATA32_HI_OFFSET
                | GBA_IO_REGISTER_JOYSTAT_OFFSET
                | GBA_IO_REGISTER_JOY_RECV_LO_OFFSET
                | GBA_IO_REGISTER_JOY_RECV_HI_OFFSET
                | GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET
                | GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET => {}
                _ => unreachable!("serial MMIO dispatch should only route serial register offsets"),
            },
            GbaSerialMode::Uart => match register_offset {
                GBA_IO_REGISTER_SIODATA8_OFFSET => {
                    self.write_normal_8_data(register_bank, value as u8)?;
                }
                GBA_IO_REGISTER_JOYCNT_OFFSET => {
                    write_joy_control_masked(register_bank, value)?;
                }
                GBA_IO_REGISTER_SIODATA32_LO_OFFSET
                | GBA_IO_REGISTER_SIODATA32_HI_OFFSET
                | GBA_IO_REGISTER_JOYSTAT_OFFSET
                | GBA_IO_REGISTER_JOY_RECV_LO_OFFSET
                | GBA_IO_REGISTER_JOY_RECV_HI_OFFSET
                | GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET
                | GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET => {}
                _ => unreachable!("serial MMIO dispatch should only route serial register offsets"),
            },
            GbaSerialMode::Gpio => {}
        }

        register_bank.read_halfword(u32::from(register_offset))
    }
}

fn write_joy_control_masked(
    register_bank: &mut GbaIoRegisterBank,
    value: u16,
) -> Result<(), DolrusError> {
    let current_joy_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET))?;
    let next_joy_control = (value & GBA_JOYBUS_CONTROL_IRQ_ENABLE_MASK)
        | (current_joy_control & !(value & GBA_JOYBUS_CONTROL_ACTIVITY_MASK) & !GBA_JOYBUS_CONTROL_IRQ_ENABLE_MASK);
    register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET), next_joy_control)
}

fn write_joybus_status_masked(
    register_bank: &mut GbaIoRegisterBank,
    value: u16,
) -> Result<(), DolrusError> {
    let current_joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?;
    let next_joybus_status = (value & GBA_JOYBUS_STATUS_WRITABLE_MASK) | (current_joybus_status & !GBA_JOYBUS_STATUS_WRITABLE_MASK);
    register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET), next_joybus_status)
}

fn write_normal_32_halfword(
    serial_controller: &GbaSerialController,
    register_bank: &mut GbaIoRegisterBank,
    register_offset: u16,
    value: u16,
) -> Result<(), DolrusError> {
    let current_word = read_serial_word(register_bank, GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SIODATA32_HI_OFFSET)?;
    let next_word = match register_offset {
        GBA_IO_REGISTER_SIODATA32_LO_OFFSET => (current_word & 0xFFFF_0000) | u32::from(value),
        GBA_IO_REGISTER_SIODATA32_HI_OFFSET => (current_word & 0x0000_FFFF) | (u32::from(value) << 16),
        _ => unreachable!("normal32 halfword writes only target SIODATA32_LO/HI"),
    };
    serial_controller.write_normal_32_data(register_bank, next_word)?;
    Ok(())
}

fn write_joybus_transmit_halfword(
    serial_controller: &GbaSerialController,
    register_bank: &mut GbaIoRegisterBank,
    register_offset: u16,
    value: u16,
) -> Result<(), DolrusError> {
    let current_word = read_serial_word(register_bank, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET)?;
    let next_word = match register_offset {
        GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET => (current_word & 0xFFFF_0000) | u32::from(value),
        GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET => (current_word & 0x0000_FFFF) | (u32::from(value) << 16),
        _ => unreachable!("joybus transmit halfword writes only target JOY_TRANS_LO/HI"),
    };
    serial_controller.write_joybus_transmit_data(register_bank, next_word)?;
    Ok(())
}

fn mark_joybus_transfer_pending(register_bank: &mut GbaIoRegisterBank) -> Result<(), DolrusError> {
    let joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?;
    register_bank.write_halfword(
        u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET),
        joybus_status | GBA_JOYBUS_STATUS_TRANSFER_PENDING_MASK,
    )
}
