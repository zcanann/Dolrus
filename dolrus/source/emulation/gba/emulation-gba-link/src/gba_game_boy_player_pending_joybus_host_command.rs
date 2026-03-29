use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialPortState};

use crate::GbaGameBoyPlayerJoybusCommand;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaGameBoyPlayerPendingJoybusHostCommand {
    command: GbaGameBoyPlayerJoybusCommand,
    joybus_control: u16,
    joybus_status: u16,
    joybus_transmit_data: u32,
}

impl GbaGameBoyPlayerPendingJoybusHostCommand {
    pub const fn new(
        command: GbaGameBoyPlayerJoybusCommand,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> Self {
        Self {
            command,
            joybus_control,
            joybus_status,
            joybus_transmit_data,
        }
    }

    pub fn from_serial_port_state(serial_port_state: &GbaSerialPortState) -> Option<Self> {
        serial_port_state.pending_joybus_host_command().map(|command| {
            Self::from_serial_joybus_command(
                command,
                serial_port_state.joybus_control(),
                serial_port_state.joybus_status(),
                serial_port_state.joybus_transmit_data(),
            )
        })
    }

    pub const fn from_serial_joybus_command(
        command: GbaSerialJoybusCommand,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> Self {
        Self::new(
            GbaGameBoyPlayerJoybusCommand::from_serial_joybus_command(command),
            joybus_control,
            joybus_status,
            joybus_transmit_data,
        )
    }

    pub const fn command(self) -> GbaGameBoyPlayerJoybusCommand {
        self.command
    }

    pub const fn joybus_control(self) -> u16 {
        self.joybus_control
    }

    pub const fn joybus_status(self) -> u16 {
        self.joybus_status
    }

    pub const fn joybus_transmit_data(self) -> u32 {
        self.joybus_transmit_data
    }

    pub fn validate_command(
        self,
        command: GbaGameBoyPlayerJoybusCommand,
        console_index: usize,
    ) -> Result<(), DolrusError> {
        if command != self.command {
            return Err(DolrusError::new(format!(
                "gba linked session expected pending Game Boy Player JoyBus command {:?} for console {}, but received {:?}",
                self.command, console_index, command
            )));
        }

        Ok(())
    }

    pub fn validate_serial_port_state(
        self,
        current_serial_port_state: &GbaSerialPortState,
        console_index: usize,
    ) -> Result<(), DolrusError> {
        match current_serial_port_state
            .pending_joybus_host_command()
            .map(GbaGameBoyPlayerJoybusCommand::from_serial_joybus_command)
        {
            Some(current_command) if current_command == self.command => {}
            Some(current_command) => {
                return Err(DolrusError::new(format!(
                    "gba linked session pending JoyBus host command for console {} changed from {:?} to {:?} before the request was serviced",
                    console_index, self.command, current_command
                )));
            }
            None => {
                return Err(DolrusError::new(format!(
                    "gba linked session no longer has a pending JoyBus host command for console {} while servicing {:?}",
                    console_index, self.command
                )));
            }
        }

        if current_serial_port_state.joybus_control() != self.joybus_control {
            return Err(DolrusError::new(format!(
                "gba linked session pending JoyBus host command for console {} changed JoyBus control from 0x{:04X} to 0x{:04X} before the request was serviced",
                console_index,
                self.joybus_control,
                current_serial_port_state.joybus_control()
            )));
        }

        if current_serial_port_state.joybus_status() != self.joybus_status {
            return Err(DolrusError::new(format!(
                "gba linked session pending JoyBus host command for console {} changed JoyBus status from 0x{:04X} to 0x{:04X} before the request was serviced",
                console_index,
                self.joybus_status,
                current_serial_port_state.joybus_status()
            )));
        }

        if current_serial_port_state.joybus_transmit_data() != self.joybus_transmit_data {
            return Err(DolrusError::new(format!(
                "gba linked session pending JoyBus host command for console {} changed JoyBus transfer payload from 0x{:08X} to 0x{:08X} before the request was serviced",
                console_index,
                self.joybus_transmit_data,
                current_serial_port_state.joybus_transmit_data()
            )));
        }

        Ok(())
    }
}
