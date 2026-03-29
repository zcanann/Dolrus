use common_errors::DolrusError;
use emulation_gba_link::GbaGameBoyPlayerPendingJoybusHostCommand;
use emulation_gba_serial::GbaSerialPortState;
use emulation_session_types::ConsoleHandle;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest {
    console_handle: ConsoleHandle,
    pending_command: GbaGameBoyPlayerPendingJoybusHostCommand,
}

impl GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest {
    pub const fn from_pending_command(
        console_handle: ConsoleHandle,
        pending_command: GbaGameBoyPlayerPendingJoybusHostCommand,
    ) -> Self {
        Self {
            console_handle,
            pending_command,
        }
    }

    pub fn from_serial_port_state(
        console_handle: ConsoleHandle,
        current_serial_port_state: &GbaSerialPortState,
    ) -> Option<Self> {
        GbaGameBoyPlayerPendingJoybusHostCommand::from_serial_port_state(current_serial_port_state)
            .map(|pending_command| Self::from_pending_command(console_handle, pending_command))
    }

    pub const fn console_handle(&self) -> ConsoleHandle {
        self.console_handle
    }

    pub const fn pending_command(&self) -> GbaGameBoyPlayerPendingJoybusHostCommand {
        self.pending_command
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
        self.pending_command
            .validate_serial_port_state(current_serial_port_state)
            .map_err(|validation_error| {
                DolrusError::new(format!(
                    "gba linked session pending JoyBus host command for console {} {}",
                    self.console_index(),
                    validation_error.message()
                ))
            })
    }
}
