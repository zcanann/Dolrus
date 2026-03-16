use common_errors::DolrusError;
use emulation_gba_link::GbaGameBoyPlayerJoybusCommand;
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialPortState};
use emulation_session_types::ConsoleHandle;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaLinkedSessionJoybusHostCommandRequest {
    command: GbaSerialJoybusCommand,
    console_handle: ConsoleHandle,
    joybus_control: u16,
    joybus_status: u16,
    joybus_transmit_data: u32,
}

impl GbaLinkedSessionJoybusHostCommandRequest {
    pub fn new(
        console_handle: ConsoleHandle,
        command: GbaSerialJoybusCommand,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> Self {
        Self {
            command,
            console_handle,
            joybus_control,
            joybus_status,
            joybus_transmit_data,
        }
    }

    pub const fn game_boy_player_joybus_command(&self) -> GbaGameBoyPlayerJoybusCommand {
        GbaGameBoyPlayerJoybusCommand::from_serial_joybus_command(self.command)
    }

    pub const fn console_handle(&self) -> ConsoleHandle {
        self.console_handle
    }

    pub const fn joybus_control(&self) -> u16 {
        self.joybus_control
    }

    pub const fn joybus_status(&self) -> u16 {
        self.joybus_status
    }

    pub const fn joybus_transmit_data(&self) -> u32 {
        self.joybus_transmit_data
    }

    pub fn console_index(&self) -> usize {
        usize::from(self.console_handle.console_index)
    }

    pub(crate) fn validate_console_handle(
        &self,
        expected_console_handle: ConsoleHandle,
    ) -> Result<(), DolrusError> {
        if self.console_handle != expected_console_handle {
            return Err(DolrusError::new(format!(
                "gba linked session expected pending JoyBus host command for session {} {:?} console {}, but received session {} {:?} console {}",
                expected_console_handle.session_id.0,
                expected_console_handle.console_kind,
                expected_console_handle.console_index,
                self.console_handle.session_id.0,
                self.console_handle.console_kind,
                self.console_handle.console_index
            )));
        }

        Ok(())
    }

    pub(crate) fn validate_pending_serial_port_state(
        &self,
        current_serial_port_state: &GbaSerialPortState,
    ) -> Result<(), DolrusError> {
        match current_serial_port_state.pending_joybus_host_command() {
            Some(current_command) if current_command == self.command => {}
            Some(current_command) => {
                return Err(DolrusError::new(format!(
                    "gba linked session pending JoyBus host command for console {} changed from {:?} to {:?} before the request was serviced",
                    self.console_index(),
                    self.command,
                    current_command
                )));
            }
            None => {
                return Err(DolrusError::new(format!(
                    "gba linked session no longer has a pending JoyBus host command for console {} while servicing {:?}",
                    self.console_index(),
                    self.command
                )));
            }
        }

        if current_serial_port_state.joybus_control() != self.joybus_control {
            return Err(DolrusError::new(format!(
                "gba linked session pending JoyBus host command for console {} changed JoyBus control from 0x{:04X} to 0x{:04X} before the request was serviced",
                self.console_index(),
                self.joybus_control,
                current_serial_port_state.joybus_control()
            )));
        }

        if current_serial_port_state.joybus_status() != self.joybus_status {
            return Err(DolrusError::new(format!(
                "gba linked session pending JoyBus host command for console {} changed JoyBus status from 0x{:04X} to 0x{:04X} before the request was serviced",
                self.console_index(),
                self.joybus_status,
                current_serial_port_state.joybus_status()
            )));
        }

        if current_serial_port_state.joybus_transmit_data() != self.joybus_transmit_data {
            return Err(DolrusError::new(format!(
                "gba linked session pending JoyBus host command for console {} changed JoyBus transfer payload from 0x{:08X} to 0x{:08X} before the request was serviced",
                self.console_index(),
                self.joybus_transmit_data,
                current_serial_port_state.joybus_transmit_data()
            )));
        }

        Ok(())
    }
}
