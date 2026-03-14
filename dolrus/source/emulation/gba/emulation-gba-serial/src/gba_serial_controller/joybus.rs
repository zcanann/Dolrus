use common_errors::DolrusError;
use emulation_gba_interrupts::{GbaInterruptKind, request_interrupt};
use emulation_gba_io::{
    GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET,
    GBA_IO_REGISTER_JOYCNT_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET, GbaIoRegisterBank,
};

use crate::{GbaSerialJoybusCommand, GbaSerialJoybusCommandOutcome, GbaSerialMode};

use super::{
    GBA_JOYBUS_CONTROL_ACTIVITY_MASK, GBA_JOYBUS_CONTROL_IRQ_ENABLE_MASK, GBA_JOYBUS_CONTROL_RECEIVE_MASK, GBA_JOYBUS_CONTROL_RESET_MASK,
    GBA_JOYBUS_CONTROL_TRANSFER_MASK, GBA_JOYBUS_STATUS_RECEIVE_MASK, GBA_JOYBUS_STATUS_TRANSFER_PENDING_MASK, GBA_JOYBUS_STATUS_WRITABLE_MASK,
    GbaSerialController,
    serial_words::{read_serial_word, write_serial_word},
};

impl GbaSerialController {
    pub fn write_joybus_control(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        value: u16,
    ) -> Result<u16, DolrusError> {
        self.ensure_joybus_mode("joybus control writes")?;

        let current_joybus_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET))?;
        let next_joybus_control = (value & GBA_JOYBUS_CONTROL_IRQ_ENABLE_MASK)
            | (current_joybus_control & !(value & GBA_JOYBUS_CONTROL_ACTIVITY_MASK) & !GBA_JOYBUS_CONTROL_IRQ_ENABLE_MASK);
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET), next_joybus_control)?;
        register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET))
    }

    pub fn write_joybus_status(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        value: u16,
    ) -> Result<u16, DolrusError> {
        self.ensure_joybus_mode("joybus status writes")?;

        let current_joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?;
        let next_joybus_status = (value & GBA_JOYBUS_STATUS_WRITABLE_MASK) | (current_joybus_status & !GBA_JOYBUS_STATUS_WRITABLE_MASK);
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET), next_joybus_status)?;
        register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))
    }

    pub fn write_joybus_transmit_data(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        value: u32,
    ) -> Result<u32, DolrusError> {
        self.ensure_joybus_mode("joybus transmit writes")?;

        let current_joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?;
        register_bank.write_halfword(
            u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET),
            current_joybus_status | GBA_JOYBUS_STATUS_TRANSFER_PENDING_MASK,
        )?;
        write_serial_word(register_bank, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET, value)?;
        read_serial_word(register_bank, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET)
    }

    pub fn execute_joybus_command(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        command: GbaSerialJoybusCommand,
    ) -> Result<GbaSerialJoybusCommandOutcome, DolrusError> {
        self.ensure_joybus_mode("joybus commands")?;

        match command {
            GbaSerialJoybusCommand::Poll => self.execute_joybus_poll(register_bank),
            GbaSerialJoybusCommand::Reset => self.execute_joybus_reset(register_bank),
            GbaSerialJoybusCommand::Receive { received_data } => self.execute_joybus_receive(register_bank, received_data),
            GbaSerialJoybusCommand::Transfer => self.execute_joybus_transfer(register_bank),
        }
    }

    fn ensure_joybus_mode(
        &self,
        action_name: &str,
    ) -> Result<(), DolrusError> {
        if self.current_mode != GbaSerialMode::JoyBus {
            return Err(DolrusError::new(format!(
                "gba serial {action_name} require JoyBus mode, but current mode is {:?}",
                self.current_mode
            )));
        }

        Ok(())
    }

    fn execute_joybus_poll(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> Result<GbaSerialJoybusCommandOutcome, DolrusError> {
        let joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))? as u8;
        Ok(GbaSerialJoybusCommandOutcome::new(false, [0x00, 0x04, joybus_status, 0x00, 0x00], 3))
    }

    fn execute_joybus_reset(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> Result<GbaSerialJoybusCommandOutcome, DolrusError> {
        let current_joybus_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET))?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET), current_joybus_control | GBA_JOYBUS_CONTROL_RESET_MASK)?;

        let joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))? as u8;
        let interrupt_requested = self.request_joybus_interrupt_if_enabled(register_bank)?;
        Ok(GbaSerialJoybusCommandOutcome::new(
            interrupt_requested,
            [0x00, 0x04, joybus_status, 0x00, 0x00],
            3,
        ))
    }

    fn execute_joybus_receive(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        received_data: u32,
    ) -> Result<GbaSerialJoybusCommandOutcome, DolrusError> {
        let current_joybus_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET))?;
        register_bank.write_halfword(
            u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET),
            current_joybus_control | GBA_JOYBUS_CONTROL_RECEIVE_MASK,
        )?;

        let current_joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?;
        let next_joybus_status = current_joybus_status | GBA_JOYBUS_STATUS_RECEIVE_MASK;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET), next_joybus_status)?;
        write_serial_word(
            register_bank,
            GBA_IO_REGISTER_JOY_RECV_LO_OFFSET,
            GBA_IO_REGISTER_JOY_RECV_HI_OFFSET,
            received_data,
        )?;

        let interrupt_requested = self.request_joybus_interrupt_if_enabled(register_bank)?;
        Ok(GbaSerialJoybusCommandOutcome::new(
            interrupt_requested,
            [next_joybus_status as u8, 0x00, 0x00, 0x00, 0x00],
            1,
        ))
    }

    fn execute_joybus_transfer(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> Result<GbaSerialJoybusCommandOutcome, DolrusError> {
        let joybus_transmit_data = read_serial_word(register_bank, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET)?;
        let joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?;
        let current_joybus_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET))?;
        register_bank.write_halfword(
            u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET),
            current_joybus_control | GBA_JOYBUS_CONTROL_TRANSFER_MASK,
        )?;
        register_bank.write_halfword(
            u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET),
            joybus_status & !GBA_JOYBUS_STATUS_TRANSFER_PENDING_MASK,
        )?;

        let interrupt_requested = self.request_joybus_interrupt_if_enabled(register_bank)?;
        let transmit_bytes = joybus_transmit_data.to_le_bytes();
        Ok(GbaSerialJoybusCommandOutcome::new(
            interrupt_requested,
            [
                transmit_bytes[0],
                transmit_bytes[1],
                transmit_bytes[2],
                transmit_bytes[3],
                joybus_status as u8,
            ],
            5,
        ))
    }

    fn request_joybus_interrupt_if_enabled(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> Result<bool, DolrusError> {
        let joybus_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYCNT_OFFSET))?;
        if joybus_control & GBA_JOYBUS_CONTROL_IRQ_ENABLE_MASK == 0 {
            return Ok(false);
        }

        request_interrupt(register_bank, GbaInterruptKind::Serial);
        Ok(true)
    }
}
