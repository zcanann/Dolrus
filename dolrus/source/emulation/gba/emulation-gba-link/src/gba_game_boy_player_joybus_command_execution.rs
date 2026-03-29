use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialJoybusCommandOutcome};

use crate::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};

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
