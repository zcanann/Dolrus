use common_errors::DolrusError;
use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerPendingJoybusHostCommand};
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialPortState};
use emulation_session_types::ConsoleHandle;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaLinkedSessionJoybusHostCommandRequest {
    console_handle: ConsoleHandle,
    pending_command: GbaGameBoyPlayerPendingJoybusHostCommand,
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
            console_handle,
            pending_command: GbaGameBoyPlayerPendingJoybusHostCommand::from_serial_joybus_command(command, joybus_control, joybus_status, joybus_transmit_data),
        }
    }

    pub fn from_serial_port_state(
        console_handle: ConsoleHandle,
        current_serial_port_state: &GbaSerialPortState,
    ) -> Option<Self> {
        GbaGameBoyPlayerPendingJoybusHostCommand::from_serial_port_state(current_serial_port_state).map(|pending_command| Self {
            console_handle,
            pending_command,
        })
    }

    pub const fn game_boy_player_joybus_command(&self) -> GbaGameBoyPlayerJoybusCommand {
        self.pending_command.command()
    }

    pub const fn console_handle(&self) -> ConsoleHandle {
        self.console_handle
    }

    pub const fn joybus_control(&self) -> u16 {
        self.pending_command.joybus_control()
    }

    pub const fn joybus_status(&self) -> u16 {
        self.pending_command.joybus_status()
    }

    pub const fn joybus_transmit_data(&self) -> u32 {
        self.pending_command.joybus_transmit_data()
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

    pub(crate) fn validate_game_boy_player_joybus_command(
        &self,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<(), DolrusError> {
        self.pending_command
            .validate_command(command, self.console_index())
    }

    pub(crate) fn validate_pending_serial_port_state(
        &self,
        current_serial_port_state: &GbaSerialPortState,
    ) -> Result<(), DolrusError> {
        self.pending_command
            .validate_serial_port_state(current_serial_port_state, self.console_index())
    }
}
