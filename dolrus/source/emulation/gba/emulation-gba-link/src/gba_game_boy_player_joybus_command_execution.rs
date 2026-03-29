use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialJoybusCommandOutcome};

use crate::{
    GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse, GbaGameBoyPlayerPendingJoybusHostCommand, execute_game_boy_player_joybus_command_packet,
};

pub fn execute_game_boy_player_joybus_command<SerialCommandExecutor>(
    command: GbaGameBoyPlayerJoybusCommand,
    serial_command_executor: SerialCommandExecutor,
) -> Result<GbaGameBoyPlayerJoybusResponse, DolrusError>
where
    SerialCommandExecutor: FnOnce(GbaSerialJoybusCommand) -> Result<GbaSerialJoybusCommandOutcome, DolrusError>,
{
    let command_outcome = serial_command_executor(command.as_serial_joybus_command())?;
    GbaGameBoyPlayerJoybusResponse::from_serial_joybus_command_outcome(command, command_outcome)
}

pub fn execute_pending_game_boy_player_joybus_command<SerialCommandExecutor>(
    pending_command: GbaGameBoyPlayerPendingJoybusHostCommand,
    console_index: usize,
    command: GbaGameBoyPlayerJoybusCommand,
    serial_command_executor: SerialCommandExecutor,
) -> Result<GbaGameBoyPlayerJoybusResponse, DolrusError>
where
    SerialCommandExecutor: FnOnce(GbaSerialJoybusCommand) -> Result<GbaSerialJoybusCommandOutcome, DolrusError>,
{
    pending_command.validate_command(command, console_index)?;
    execute_game_boy_player_joybus_command(command, serial_command_executor)
}

pub fn execute_pending_game_boy_player_joybus_command_packet<SerialCommandExecutor>(
    pending_command: GbaGameBoyPlayerPendingJoybusHostCommand,
    console_index: usize,
    command_packet: &[u8],
    serial_command_executor: SerialCommandExecutor,
) -> Result<([u8; 5], usize), DolrusError>
where
    SerialCommandExecutor: FnOnce(GbaSerialJoybusCommand) -> Result<GbaSerialJoybusCommandOutcome, DolrusError>,
{
    execute_game_boy_player_joybus_command_packet(command_packet, |command| {
        execute_pending_game_boy_player_joybus_command(pending_command, console_index, command, serial_command_executor)
    })
}
