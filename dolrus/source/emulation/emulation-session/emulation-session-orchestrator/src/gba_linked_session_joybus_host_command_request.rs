use emulation_gba_link::GbaGameBoyPlayerJoybusCommand;
use emulation_gba_serial::GbaSerialJoybusCommand;
use emulation_session_types::ConsoleHandle;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaLinkedSessionJoybusHostCommandRequest {
    command: GbaSerialJoybusCommand,
    console_handle: ConsoleHandle,
}

impl GbaLinkedSessionJoybusHostCommandRequest {
    pub fn new(
        console_handle: ConsoleHandle,
        command: GbaSerialJoybusCommand,
    ) -> Self {
        Self { command, console_handle }
    }

    pub(crate) const fn serial_command(&self) -> GbaSerialJoybusCommand {
        self.command
    }

    pub const fn game_boy_player_joybus_command(&self) -> GbaGameBoyPlayerJoybusCommand {
        GbaGameBoyPlayerJoybusCommand::from_serial_joybus_command(self.command)
    }

    pub const fn console_handle(&self) -> ConsoleHandle {
        self.console_handle
    }

    pub fn console_index(&self) -> usize {
        usize::from(self.console_handle.console_index)
    }
}
