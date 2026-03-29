use common_errors::DolrusError;

use crate::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};

pub fn execute_game_boy_player_joybus_command_packet<CommandExecutor>(
    command_packet: &[u8],
    command_executor: CommandExecutor,
) -> Result<([u8; 5], usize), DolrusError>
where
    CommandExecutor: FnOnce(GbaGameBoyPlayerJoybusCommand) -> Result<GbaGameBoyPlayerJoybusResponse, DolrusError>,
{
    let command = GbaGameBoyPlayerJoybusCommand::decode(command_packet)?;
    let response = command_executor(command)?;
    Ok(response.encode())
}
