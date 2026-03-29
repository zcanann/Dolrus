use common_errors::DolrusError;
use emulation_gba_link::{
    GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse,
    execute_game_boy_player_joybus_command_packet as execute_game_boy_player_joybus_packet_exchange,
};

use crate::{GbaLinkedSession, GbaLinkedSessionJoybusHostCommandRequest};

impl GbaLinkedSession {
    pub fn execute_game_boy_player_joybus_command(
        &mut self,
        console_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<GbaGameBoyPlayerJoybusResponse, DolrusError> {
        let command_outcome = self
            .machine_mut(console_index)?
            .execute_serial_joybus_command(command.as_serial_joybus_command())?;
        GbaGameBoyPlayerJoybusResponse::from_serial_joybus_command_outcome(command, command_outcome)
    }

    pub fn execute_game_boy_player_joybus_command_packet(
        &mut self,
        console_index: usize,
        command_packet: &[u8],
    ) -> Result<([u8; 5], usize), DolrusError> {
        execute_game_boy_player_joybus_packet_exchange(command_packet, |command| {
            self.execute_game_boy_player_joybus_command(console_index, command)
        })
    }

    pub fn execute_pending_game_boy_player_joybus_command(
        &mut self,
        request: GbaLinkedSessionJoybusHostCommandRequest,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<GbaGameBoyPlayerJoybusResponse, DolrusError> {
        self.validate_pending_game_boy_player_joybus_request(request, command)?;
        self.execute_game_boy_player_joybus_command(request.console_index(), command)
    }

    pub fn execute_pending_game_boy_player_joybus_command_packet(
        &mut self,
        request: GbaLinkedSessionJoybusHostCommandRequest,
        command_packet: &[u8],
    ) -> Result<([u8; 5], usize), DolrusError> {
        execute_game_boy_player_joybus_packet_exchange(command_packet, |command| {
            self.execute_pending_game_boy_player_joybus_command(request, command)
        })
    }

    fn validate_pending_game_boy_player_joybus_request(
        &self,
        request: GbaLinkedSessionJoybusHostCommandRequest,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<(), DolrusError> {
        let console_index = request.console_index();
        let expected_command = request.game_boy_player_joybus_command();
        if command != expected_command {
            return Err(DolrusError::new(format!(
                "gba linked session expected pending Game Boy Player JoyBus command {:?} for console {}, but received {:?}",
                expected_command, console_index, command
            )));
        }

        let current_serial_port_state = self.machine(console_index)?.serial_port_state()?;
        request.validate_console_handle(self.topology_summary().console_handles()[console_index])?;
        request.validate_pending_serial_port_state(&current_serial_port_state)
    }
}
