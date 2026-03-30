use common_errors::DolrusError;
use emulation_gba_link::{
    GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse, execute_game_boy_player_joybus_command, execute_game_boy_player_joybus_command_packet,
    execute_pending_game_boy_player_joybus_command, execute_pending_game_boy_player_joybus_command_packet,
};

use crate::{
    GbaLinkedSession, GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest, GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand,
    GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionServicedJoybusHostCommand,
};

impl GbaLinkedSession {
    pub fn execute_joybus_command_packet(
        &mut self,
        console_index: usize,
        command_packet: &[u8],
    ) -> Result<([u8; 5], usize), DolrusError> {
        self.execute_game_boy_player_joybus_command_packet(console_index, command_packet)
    }

    pub fn execute_game_boy_player_joybus_command(
        &mut self,
        console_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<GbaGameBoyPlayerJoybusResponse, DolrusError> {
        self.ensure_direct_game_boy_player_joybus_command_is_safe(console_index, command)?;

        execute_game_boy_player_joybus_command(command, |serial_command| {
            self.machine_mut(console_index)?
                .execute_serial_joybus_command(serial_command)
        })
    }

    pub fn execute_game_boy_player_joybus_command_packet(
        &mut self,
        console_index: usize,
        command_packet: &[u8],
    ) -> Result<([u8; 5], usize), DolrusError> {
        execute_game_boy_player_joybus_command_packet(command_packet, |command| self.execute_game_boy_player_joybus_command(console_index, command))
    }

    pub fn execute_pending_game_boy_player_joybus_command(
        &mut self,
        request: GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<GbaGameBoyPlayerJoybusResponse, DolrusError> {
        self.validate_pending_game_boy_player_joybus_request(request)?;
        execute_pending_game_boy_player_joybus_command(request.pending_command(), command, |serial_command| {
            self.machine_mut(request.console_index())?
                .execute_serial_joybus_command(serial_command)
        })
    }

    pub fn execute_pending_game_boy_player_joybus_command_packet(
        &mut self,
        request: GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
        command_packet: &[u8],
    ) -> Result<([u8; 5], usize), DolrusError> {
        self.validate_pending_game_boy_player_joybus_request(request)?;
        execute_pending_game_boy_player_joybus_command_packet(request.pending_command(), command_packet, |serial_command| {
            self.machine_mut(request.console_index())?
                .execute_serial_joybus_command(serial_command)
        })
    }

    pub fn execute_pending_joybus_host_command(
        &mut self,
        request: GbaLinkedSessionJoybusHostCommandRequest,
    ) -> Result<GbaLinkedSessionServicedJoybusHostCommand, DolrusError> {
        match request {
            GbaLinkedSessionJoybusHostCommandRequest::GameBoyPlayer(request) => {
                let response = self.execute_pending_game_boy_player_joybus_command(request, request.pending_command().command())?;
                Ok(GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand::new(request, response).into())
            }
        }
    }

    pub fn execute_pending_joybus_host_command_packet(
        &mut self,
        request: GbaLinkedSessionJoybusHostCommandRequest,
        command_packet: &[u8],
    ) -> Result<([u8; 5], usize), DolrusError> {
        match request {
            GbaLinkedSessionJoybusHostCommandRequest::GameBoyPlayer(request) => {
                self.execute_pending_game_boy_player_joybus_command_packet(request, command_packet)
            }
        }
    }

    fn validate_pending_game_boy_player_joybus_request(
        &self,
        request: GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
    ) -> Result<(), DolrusError> {
        let console_index = request.console_index();
        let current_serial_port_state = self.machine(console_index)?.serial_port_state()?;
        request.validate_console_handle(self.topology_summary().console_handles()[console_index])?;
        request.validate_pending_serial_port_state(&current_serial_port_state)
    }

    fn ensure_direct_game_boy_player_joybus_command_is_safe(
        &self,
        console_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<(), DolrusError> {
        if command != GbaGameBoyPlayerJoybusCommand::Transfer {
            return Ok(());
        }

        let Some(pending_joybus_host_command) = self
            .machine(console_index)?
            .pending_serial_joybus_host_command()?
        else {
            return Ok(());
        };

        Err(DolrusError::new(format!(
            "gba linked session cannot execute a direct Game Boy Player JoyBus command for console {console_index} while pending JoyBus host command {:?} remains blocked; use the pending JoyBus host command API instead",
            pending_joybus_host_command
        )))
    }
}
