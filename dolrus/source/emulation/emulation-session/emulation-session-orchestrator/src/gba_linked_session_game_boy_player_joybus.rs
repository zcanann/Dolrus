use common_errors::DolrusError;
use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};

use crate::GbaLinkedSession;

impl GbaLinkedSession {
    pub fn execute_game_boy_player_joybus_command(
        &mut self,
        console_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<GbaGameBoyPlayerJoybusResponse, DolrusError> {
        let command_outcome = self.execute_joybus_host_command(console_index, command.as_serial_joybus_command())?;
        GbaGameBoyPlayerJoybusResponse::from_serial_joybus_command_outcome(command, command_outcome)
    }

    pub fn execute_game_boy_player_joybus_command_packet(
        &mut self,
        console_index: usize,
        command_packet: &[u8],
    ) -> Result<([u8; 5], usize), DolrusError> {
        let command = GbaGameBoyPlayerJoybusCommand::decode(command_packet)?;
        let response = self.execute_game_boy_player_joybus_command(console_index, command)?;
        Ok(response.encode())
    }
}
