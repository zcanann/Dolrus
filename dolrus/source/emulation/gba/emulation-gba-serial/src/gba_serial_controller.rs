use common_errors::DolrusError;
use emulation_gba_interrupts::{GbaInterruptKind, request_interrupt};
use emulation_gba_io::{
    GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET,
    GBA_IO_REGISTER_JOYCNT_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET, GBA_IO_REGISTER_SIODATA8_OFFSET, GBA_IO_REGISTER_SIODATA32_HI_OFFSET,
    GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SIOMLT_SEND_OFFSET, GBA_IO_REGISTER_SIOMULTI0_OFFSET, GBA_IO_REGISTER_SIOMULTI1_OFFSET,
    GBA_IO_REGISTER_SIOMULTI2_OFFSET, GBA_IO_REGISTER_SIOMULTI3_OFFSET, GbaIoRegisterBank,
};

use crate::{
    GbaSerialControl, GbaSerialJoybusCommand, GbaSerialJoybusCommandOutcome, GbaSerialMode, GbaSerialPortState, GbaSerialStepOutcome,
    GbaSerialTransferCompletion, GbaSerialTransferRequest,
};

const GBA_SERIAL_CLOCK_SIGNAL_MASK: u16 = 0x0001;
const GBA_SERIAL_INPUT_SIGNAL_MASK: u16 = 0x0004;
const GBA_JOYBUS_CONTROL_ACTIVITY_MASK: u16 = 0x0007;
const GBA_JOYBUS_CONTROL_IRQ_ENABLE_MASK: u16 = 0x0040;
const GBA_JOYBUS_CONTROL_RESET_MASK: u16 = 0x0001;
const GBA_JOYBUS_CONTROL_RECEIVE_MASK: u16 = 0x0002;
const GBA_JOYBUS_CONTROL_TRANSFER_MASK: u16 = 0x0004;
const GBA_JOYBUS_STATUS_RECEIVE_MASK: u16 = 0x0002;
const GBA_JOYBUS_STATUS_TRANSFER_PENDING_MASK: u16 = 0x0008;
const GBA_JOYBUS_STATUS_WRITABLE_MASK: u16 = 0x0030;
const GBA_SERIAL_MAX_CONNECTED_DEVICE_COUNT: u8 = 3;
const GBA_SERIAL_MULTIPLAYER_STATUS_PRESERVE_MASK: u16 = 0x00FC;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaSerialController {
    active_transfer_cycle_count: Option<u32>,
    connected_device_count: u8,
    current_mode: GbaSerialMode,
    multiplayer_device_id: u8,
    multiplayer_ready: bool,
    remaining_transfer_cycle_count: Option<u32>,
}

impl Default for GbaSerialController {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaSerialController {
    pub fn new() -> Self {
        Self {
            active_transfer_cycle_count: None,
            connected_device_count: 0,
            current_mode: GbaSerialMode::Gpio,
            multiplayer_device_id: 0,
            multiplayer_ready: true,
            remaining_transfer_cycle_count: None,
        }
    }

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
            self.remaining_transfer_cycle_count,
            self.active_transfer_cycle_count
                .or(configured_transfer_cycle_count),
        ))
    }

    pub fn active_transfer(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<Option<GbaSerialTransferRequest>, DolrusError> {
        Ok(self.port_state(register_bank)?.active_transfer())
    }

    pub fn advance_transfer_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) -> bool {
        let Some(remaining_transfer_cycle_count) = self.remaining_transfer_cycle_count else {
            return false;
        };

        if remaining_transfer_cycle_count == 0 || elapsed_cycles == 0 {
            return false;
        }

        if elapsed_cycles >= remaining_transfer_cycle_count {
            self.remaining_transfer_cycle_count = Some(0);
            return true;
        }

        self.remaining_transfer_cycle_count = Some(remaining_transfer_cycle_count - elapsed_cycles);
        false
    }

    pub fn step_local_transfer_cycles(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        elapsed_cycles: u32,
    ) -> Result<GbaSerialStepOutcome, DolrusError> {
        let Some(active_transfer) = self.active_transfer(register_bank)? else {
            return Ok(GbaSerialStepOutcome::default());
        };

        match active_transfer {
            GbaSerialTransferRequest::Multiplayer { .. } => Ok(GbaSerialStepOutcome::default()),
            GbaSerialTransferRequest::Normal8 { remaining_cycle_count, .. } | GbaSerialTransferRequest::Normal32 { remaining_cycle_count, .. } => {
                let mut step_outcome = GbaSerialStepOutcome::default();
                if remaining_cycle_count == 0 || elapsed_cycles == 0 {
                    return Ok(step_outcome);
                }

                step_outcome.record_advanced_transfer();
                if self.advance_transfer_cycles(elapsed_cycles) {
                    step_outcome.record_transfer_ready_to_finish();
                }

                Ok(step_outcome)
            }
        }
    }

    pub fn activate_secondary_multiplayer_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> Result<(), DolrusError> {
        if self.current_mode != GbaSerialMode::Multiplayer {
            return Err(DolrusError::new(format!(
                "gba serial secondary multiplayer activation requires multiplayer mode, but current mode is {:?}",
                self.current_mode
            )));
        }
        if self.multiplayer_device_id == 0 {
            return Err(DolrusError::new(
                "gba serial secondary multiplayer activation cannot target multiplayer device 0",
            ));
        }

        let previous_serial_control = GbaSerialControl::new(register_bank.serial_control());
        if previous_serial_control.multiplayer_busy() || self.remaining_transfer_cycle_count.is_some() {
            return Err(DolrusError::new(
                "gba serial secondary multiplayer activation requested while a transfer is already active",
            ));
        }

        let next_serial_control = previous_serial_control
            .with_multiplayer_busy_filled()
            .register_value();
        register_bank.set_serial_control_register_value(next_serial_control);
        self.synchronize_multiplayer_state(register_bank);
        self.refresh_transfer_progress(
            register_bank,
            self.current_mode,
            previous_serial_control,
            GbaSerialControl::new(register_bank.serial_control()),
        )?;

        Ok(())
    }

    pub fn activate_secondary_normal_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        transfer_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        if self.current_mode != GbaSerialMode::Normal8 && self.current_mode != GbaSerialMode::Normal32 {
            return Err(DolrusError::new(format!(
                "gba serial secondary normal activation requires normal mode, but current mode is {:?}",
                self.current_mode
            )));
        }

        let previous_serial_control = GbaSerialControl::new(register_bank.serial_control());
        if previous_serial_control.normal_start_requested() || self.remaining_transfer_cycle_count.is_some() {
            return Err(DolrusError::new(
                "gba serial secondary normal activation requested while a transfer is already active",
            ));
        }

        let next_serial_control = previous_serial_control
            .with_normal_start_filled()
            .register_value();
        register_bank.set_serial_control_register_value(next_serial_control);
        self.remaining_transfer_cycle_count = Some(transfer_cycle_count);
        self.active_transfer_cycle_count = Some(transfer_cycle_count);

        Ok(())
    }

    fn finish_multiplayer_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        received_data: [u16; 4],
    ) -> Result<bool, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET), received_data[0])?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET), received_data[1])?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET), received_data[2])?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET), received_data[3])?;

        let next_serial_control = GbaSerialControl::new(register_bank.serial_control())
            .with_multiplayer_busy_cleared()
            .with_multiplayer_id(self.multiplayer_device_id)
            .register_value();
        register_bank.set_serial_control_register_value(next_serial_control);
        self.remaining_transfer_cycle_count = None;
        self.active_transfer_cycle_count = None;
        self.set_mode_control_signal(register_bank, GBA_SERIAL_CLOCK_SIGNAL_MASK, true);

        if GbaSerialControl::new(next_serial_control).irq_enabled() {
            request_interrupt(register_bank, GbaInterruptKind::Serial);
            return Ok(true);
        }

        Ok(false)
    }

    fn finish_normal_8_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        received_value: u8,
    ) -> Result<bool, DolrusError> {
        let next_serial_control = GbaSerialControl::new(register_bank.serial_control())
            .with_normal_start_cleared()
            .register_value();
        register_bank.set_serial_control_register_value(next_serial_control);
        self.remaining_transfer_cycle_count = None;
        self.active_transfer_cycle_count = None;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIODATA8_OFFSET), u16::from(received_value))?;

        if GbaSerialControl::new(next_serial_control).irq_enabled() {
            request_interrupt(register_bank, GbaInterruptKind::Serial);
            return Ok(true);
        }

        Ok(false)
    }

    fn finish_normal_32_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        received_value: u32,
    ) -> Result<bool, DolrusError> {
        let next_serial_control = GbaSerialControl::new(register_bank.serial_control())
            .with_normal_start_cleared()
            .register_value();
        register_bank.set_serial_control_register_value(next_serial_control);
        self.remaining_transfer_cycle_count = None;
        self.active_transfer_cycle_count = None;
        write_serial_word(
            register_bank,
            GBA_IO_REGISTER_SIODATA32_LO_OFFSET,
            GBA_IO_REGISTER_SIODATA32_HI_OFFSET,
            received_value,
        )?;

        if GbaSerialControl::new(next_serial_control).irq_enabled() {
            request_interrupt(register_bank, GbaInterruptKind::Serial);
            return Ok(true);
        }

        Ok(false)
    }

    pub fn finish_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        completion: GbaSerialTransferCompletion,
    ) -> Result<bool, DolrusError> {
        let Some(active_transfer) = self.active_transfer(register_bank)? else {
            return Err(DolrusError::new("gba serial transfer completion requested with no active transfer"));
        };

        if active_transfer.mode() != completion.mode() {
            return Err(DolrusError::new(format!(
                "gba serial transfer completion mode {:?} does not match active transfer mode {:?}",
                completion.mode(),
                active_transfer.mode()
            )));
        }

        match completion {
            GbaSerialTransferCompletion::Multiplayer { received_data } => self.finish_multiplayer_transfer(register_bank, received_data),
            GbaSerialTransferCompletion::Normal8 { received_value } => self.finish_normal_8_transfer(register_bank, received_value),
            GbaSerialTransferCompletion::Normal32 { received_value } => self.finish_normal_32_transfer(register_bank, received_value),
        }
    }

    pub fn write_joybus_control(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        value: u16,
    ) -> Result<u16, DolrusError> {
        if self.current_mode != GbaSerialMode::JoyBus {
            return Err(DolrusError::new(format!(
                "gba serial joybus control writes require JoyBus mode, but current mode is {:?}",
                self.current_mode
            )));
        }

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
        if self.current_mode != GbaSerialMode::JoyBus {
            return Err(DolrusError::new(format!(
                "gba serial joybus status writes require JoyBus mode, but current mode is {:?}",
                self.current_mode
            )));
        }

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
        if self.current_mode != GbaSerialMode::JoyBus {
            return Err(DolrusError::new(format!(
                "gba serial joybus transmit writes require JoyBus mode, but current mode is {:?}",
                self.current_mode
            )));
        }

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

    pub fn write_multiplayer_send_data(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        send_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMLT_SEND_OFFSET), send_value)?;
        Ok(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOMLT_SEND_OFFSET))?)
    }

    pub fn write_normal_8_data(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        send_value: u8,
    ) -> Result<u8, DolrusError> {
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

    pub fn set_connected_device_count(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        connected_device_count: u8,
    ) -> Result<(), DolrusError> {
        if connected_device_count > GBA_SERIAL_MAX_CONNECTED_DEVICE_COUNT {
            return Err(DolrusError::new(format!(
                "gba serial connected device count {connected_device_count} exceeds the 0..=3 hardware-supported range"
            )));
        }

        self.connected_device_count = connected_device_count;
        self.synchronize_multiplayer_state(register_bank);
        Ok(())
    }

    pub fn set_multiplayer_ready(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        multiplayer_ready: bool,
    ) {
        self.multiplayer_ready = multiplayer_ready;
        self.synchronize_multiplayer_state(register_bank);
    }

    pub fn set_multiplayer_device_id(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        multiplayer_device_id: u8,
    ) -> u8 {
        self.multiplayer_device_id = multiplayer_device_id & 0x03;
        self.synchronize_multiplayer_state(register_bank);
        self.multiplayer_device_id
    }

    fn transfer_cycle_count(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<Option<u32>, DolrusError> {
        let serial_control = GbaSerialControl::new(register_bank.serial_control());

        let cycle_count = match self.current_mode {
            GbaSerialMode::Normal8 => {
                if serial_control.normal_uses_internal_clock() {
                    Some(64)
                } else {
                    Some(512)
                }
            }
            GbaSerialMode::Normal32 => {
                if serial_control.normal_uses_internal_clock() {
                    Some(256)
                } else {
                    Some(2_048)
                }
            }
            GbaSerialMode::Multiplayer => Some(
                serial_control
                    .multiplayer_baud_rate()
                    .transfer_cycles_for_connected_device_count(self.connected_device_count)?,
            ),
            GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => None,
        };

        Ok(cycle_count)
    }

    pub fn write_mode_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        value: u16,
    ) -> Result<u16, DolrusError> {
        let previous_mode = self.current_mode;
        let current_mode_control = register_bank.mode_control();
        let next_mode_selection_control = (current_mode_control & 0x01FF) | (value & 0xC000);
        let next_mode = GbaSerialMode::from_control_registers(register_bank.serial_control(), next_mode_selection_control);
        let next_mode_control = if next_mode == GbaSerialMode::Gpio {
            (next_mode_selection_control & 0xC000) | (value & 0x01FF)
        } else {
            (next_mode_selection_control & 0xC00F) | (value & 0x01F0)
        };

        register_bank.set_mode_control_register_value(next_mode_control);
        self.current_mode = next_mode;
        if self.current_mode != previous_mode {
            self.active_transfer_cycle_count = None;
            self.remaining_transfer_cycle_count = None;
        }
        self.synchronize_multiplayer_state(register_bank);
        Ok(register_bank.mode_control())
    }

    pub fn write_serial_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        value: u16,
    ) -> Result<u16, DolrusError> {
        let previous_mode = self.current_mode;
        let previous_serial_control = GbaSerialControl::new(register_bank.serial_control());

        self.current_mode = GbaSerialMode::from_control_registers(value & 0x7FFF, register_bank.mode_control());
        let mut next_serial_control = value & 0x7FFF;

        match self.current_mode {
            GbaSerialMode::Multiplayer => {
                next_serial_control &= 0x7F83;
                next_serial_control = GbaSerialControl::new(next_serial_control)
                    .with_multiplayer_slave(self.multiplayer_device_id != 0 || self.connected_device_count == 0)
                    .with_multiplayer_id(self.multiplayer_device_id)
                    .register_value();
                next_serial_control |= previous_serial_control.register_value() & GBA_SERIAL_MULTIPLAYER_STATUS_PRESERVE_MASK;
                self.set_mode_control_signal(register_bank, GBA_SERIAL_CLOCK_SIGNAL_MASK, true);
            }
            GbaSerialMode::Normal8 | GbaSerialMode::Normal32 => {
                if GbaSerialControl::new(next_serial_control).normal_serial_clock_high() {
                    self.set_mode_control_signal(register_bank, GBA_SERIAL_CLOCK_SIGNAL_MASK, true);
                }
            }
            GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => {}
        }

        next_serial_control = match self.current_mode {
            GbaSerialMode::Normal8 | GbaSerialMode::Normal32 => GbaSerialControl::new(next_serial_control)
                .with_normal_serial_in_filled()
                .register_value(),
            GbaSerialMode::Multiplayer => GbaSerialControl::new(next_serial_control)
                .with_multiplayer_ready(self.multiplayer_ready)
                .register_value(),
            GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => next_serial_control,
        };
        register_bank.set_serial_control_register_value(next_serial_control);
        self.synchronize_multiplayer_state(register_bank);

        if self.current_mode == GbaSerialMode::Multiplayer
            && GbaSerialControl::new(next_serial_control).multiplayer_busy()
            && !previous_serial_control.multiplayer_busy()
            && self.multiplayer_device_id == 0
        {
            self.begin_multiplayer_transfer(register_bank)?;
        }

        self.refresh_transfer_progress(
            register_bank,
            previous_mode,
            previous_serial_control,
            GbaSerialControl::new(next_serial_control),
        )?;

        Ok(register_bank.serial_control())
    }

    fn begin_multiplayer_transfer(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> Result<(), DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI0_OFFSET), 0xFFFF)?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI1_OFFSET), 0xFFFF)?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI2_OFFSET), 0xFFFF)?;
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOMULTI3_OFFSET), 0xFFFF)?;
        self.set_mode_control_signal(register_bank, GBA_SERIAL_CLOCK_SIGNAL_MASK, false);
        Ok(())
    }

    fn set_mode_control_signal(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        signal_mask: u16,
        signal_high: bool,
    ) {
        let current_mode_control = register_bank.mode_control();
        let next_mode_control = if signal_high {
            current_mode_control | signal_mask
        } else {
            current_mode_control & !signal_mask
        };
        register_bank.set_mode_control_register_value(next_mode_control);
    }

    fn synchronize_multiplayer_state(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) {
        if self.current_mode != GbaSerialMode::Multiplayer {
            return;
        }

        let next_serial_control = GbaSerialControl::new(register_bank.serial_control())
            .with_multiplayer_slave(self.multiplayer_device_id != 0 || self.connected_device_count == 0)
            .with_multiplayer_id(self.multiplayer_device_id)
            .with_multiplayer_ready(self.multiplayer_ready)
            .register_value();
        register_bank.set_serial_control_register_value(next_serial_control);
        self.set_mode_control_signal(register_bank, GBA_SERIAL_INPUT_SIGNAL_MASK, self.multiplayer_device_id != 0);
    }

    fn refresh_transfer_progress(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        previous_mode: GbaSerialMode,
        previous_serial_control: GbaSerialControl,
        next_serial_control: GbaSerialControl,
    ) -> Result<(), DolrusError> {
        let previous_transfer_active = Self::transfer_is_active(previous_mode, previous_serial_control);
        let next_transfer_active = Self::transfer_is_active(self.current_mode, next_serial_control);

        if !next_transfer_active {
            self.active_transfer_cycle_count = None;
            self.remaining_transfer_cycle_count = None;
            return Ok(());
        }

        if self.current_mode == previous_mode
            && previous_transfer_active
            && self.remaining_transfer_cycle_count.is_some()
            && self.active_transfer_cycle_count.is_some()
        {
            return Ok(());
        }

        let Some(transfer_cycle_count) = self.transfer_cycle_count(register_bank)? else {
            return Err(DolrusError::new(format!(
                "gba serial mode {:?} does not expose transfer timing for an active transfer",
                self.current_mode
            )));
        };
        self.active_transfer_cycle_count = Some(transfer_cycle_count);
        self.remaining_transfer_cycle_count = Some(transfer_cycle_count);
        Ok(())
    }

    const fn transfer_is_active(
        mode: GbaSerialMode,
        serial_control: GbaSerialControl,
    ) -> bool {
        match mode {
            GbaSerialMode::Normal8 | GbaSerialMode::Normal32 => serial_control.normal_start_requested(),
            GbaSerialMode::Multiplayer => serial_control.multiplayer_busy(),
            GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => false,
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

fn write_serial_word(
    register_bank: &mut GbaIoRegisterBank,
    lower_register_offset: u16,
    upper_register_offset: u16,
    value: u32,
) -> Result<(), DolrusError> {
    register_bank.write_halfword(u32::from(lower_register_offset), value as u16)?;
    register_bank.write_halfword(u32::from(upper_register_offset), (value >> 16) as u16)
}

fn read_serial_word(
    register_bank: &GbaIoRegisterBank,
    lower_register_offset: u16,
    upper_register_offset: u16,
) -> Result<u32, DolrusError> {
    Ok(u32::from(register_bank.read_halfword(u32::from(lower_register_offset))?)
        | (u32::from(register_bank.read_halfword(u32::from(upper_register_offset))?) << 16))
}
