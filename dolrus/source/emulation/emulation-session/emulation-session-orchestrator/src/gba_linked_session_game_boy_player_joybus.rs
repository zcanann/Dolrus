use common_errors::DolrusError;
use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};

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
        let command = GbaGameBoyPlayerJoybusCommand::decode(command_packet)?;
        let response = self.execute_game_boy_player_joybus_command(console_index, command)?;
        Ok(response.encode())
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
        let command = GbaGameBoyPlayerJoybusCommand::decode(command_packet)?;
        let response = self.execute_pending_game_boy_player_joybus_command(request, command)?;
        Ok(response.encode())
    }

    fn validate_pending_game_boy_player_joybus_request(
        &self,
        request: GbaLinkedSessionJoybusHostCommandRequest,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<(), DolrusError> {
        let expected_command = request.game_boy_player_joybus_command();
        if command != expected_command {
            return Err(DolrusError::new(format!(
                "gba linked session expected pending Game Boy Player JoyBus command {:?} for console {}, but received {:?}",
                expected_command,
                request.console_index(),
                command
            )));
        }

        let pending_command = self
            .machine(request.console_index())?
            .pending_serial_joybus_host_command()?;
        match pending_command {
            Some(current_command) if current_command == request.serial_command() => Ok(()),
            Some(current_command) => Err(DolrusError::new(format!(
                "gba linked session pending JoyBus host command for console {} changed from {:?} to {:?} before the request was serviced",
                request.console_index(),
                request.serial_command(),
                current_command
            ))),
            None => Err(DolrusError::new(format!(
                "gba linked session no longer has a pending JoyBus host command for console {} while servicing {:?}",
                request.console_index(),
                request.serial_command()
            ))),
        }
    }
}
