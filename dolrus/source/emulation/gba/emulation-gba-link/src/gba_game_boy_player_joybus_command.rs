use common_errors::DolrusError;
use emulation_gba_serial::GbaSerialJoybusCommand;

const GBA_GAME_BOY_PLAYER_COMMAND_PACKET_LEN: usize = 5;
const GBA_GAME_BOY_PLAYER_POLL_COMMAND_BYTE: u8 = 0x00;
const GBA_GAME_BOY_PLAYER_RESET_COMMAND_BYTE: u8 = 0xFF;
const GBA_GAME_BOY_PLAYER_TRANSFER_COMMAND_BYTE: u8 = 0x14;
const GBA_GAME_BOY_PLAYER_RECEIVE_COMMAND_BYTE: u8 = 0x15;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaGameBoyPlayerJoybusCommand {
    Poll,
    Reset,
    Receive { received_data: u32 },
    Transfer,
}

impl GbaGameBoyPlayerJoybusCommand {
    pub const fn from_serial_joybus_command(command: GbaSerialJoybusCommand) -> Self {
        match command {
            GbaSerialJoybusCommand::Poll => Self::Poll,
            GbaSerialJoybusCommand::Reset => Self::Reset,
            GbaSerialJoybusCommand::Receive { received_data } => Self::Receive { received_data },
            GbaSerialJoybusCommand::Transfer => Self::Transfer,
        }
    }

    pub const fn as_serial_joybus_command(self) -> GbaSerialJoybusCommand {
        match self {
            Self::Poll => GbaSerialJoybusCommand::Poll,
            Self::Reset => GbaSerialJoybusCommand::Reset,
            Self::Receive { received_data } => GbaSerialJoybusCommand::Receive { received_data },
            Self::Transfer => GbaSerialJoybusCommand::Transfer,
        }
    }

    pub const fn command_len(self) -> usize {
        match self {
            Self::Poll | Self::Reset | Self::Transfer => 1,
            Self::Receive { .. } => GBA_GAME_BOY_PLAYER_COMMAND_PACKET_LEN,
        }
    }

    pub const fn command_byte(self) -> u8 {
        match self {
            Self::Poll => GBA_GAME_BOY_PLAYER_POLL_COMMAND_BYTE,
            Self::Reset => GBA_GAME_BOY_PLAYER_RESET_COMMAND_BYTE,
            Self::Receive { .. } => GBA_GAME_BOY_PLAYER_RECEIVE_COMMAND_BYTE,
            Self::Transfer => GBA_GAME_BOY_PLAYER_TRANSFER_COMMAND_BYTE,
        }
    }

    pub fn encode(self) -> ([u8; GBA_GAME_BOY_PLAYER_COMMAND_PACKET_LEN], usize) {
        let mut encoded_bytes = [0; GBA_GAME_BOY_PLAYER_COMMAND_PACKET_LEN];
        encoded_bytes[0] = self.command_byte();

        if let Self::Receive { received_data } = self {
            encoded_bytes[1..].copy_from_slice(&received_data.to_le_bytes());
        }

        (encoded_bytes, self.command_len())
    }

    pub fn decode(command_bytes: &[u8]) -> Result<Self, DolrusError> {
        let Some(&command_byte) = command_bytes.first() else {
            return Err(DolrusError::new(
                "game boy player joybus command packets must include at least one command byte",
            ));
        };

        match command_byte {
            GBA_GAME_BOY_PLAYER_POLL_COMMAND_BYTE => Self::decode_command_without_payload(command_bytes, "poll", Self::Poll),
            GBA_GAME_BOY_PLAYER_RESET_COMMAND_BYTE => Self::decode_command_without_payload(command_bytes, "reset", Self::Reset),
            GBA_GAME_BOY_PLAYER_TRANSFER_COMMAND_BYTE => Self::decode_command_without_payload(command_bytes, "transfer", Self::Transfer),
            GBA_GAME_BOY_PLAYER_RECEIVE_COMMAND_BYTE => {
                if command_bytes.len() != GBA_GAME_BOY_PLAYER_COMMAND_PACKET_LEN {
                    return Err(DolrusError::new(format!(
                        "game boy player receive packets must contain {GBA_GAME_BOY_PLAYER_COMMAND_PACKET_LEN} bytes, but {} were provided",
                        command_bytes.len()
                    )));
                }

                Ok(Self::Receive {
                    received_data: u32::from_le_bytes([
                        command_bytes[1],
                        command_bytes[2],
                        command_bytes[3],
                        command_bytes[4],
                    ]),
                })
            }
            _ => Err(DolrusError::new(format!(
                "game boy player joybus command byte 0x{command_byte:02X} is not supported"
            ))),
        }
    }

    fn decode_command_without_payload(
        command_bytes: &[u8],
        command_name: &str,
        command: Self,
    ) -> Result<Self, DolrusError> {
        if command_bytes.len() != 1 {
            return Err(DolrusError::new(format!(
                "game boy player {command_name} packets must contain exactly 1 byte, but {} were provided",
                command_bytes.len()
            )));
        }

        Ok(command)
    }
}
