use common_errors::DolrusError;
use emulation_gba_serial::GbaSerialJoybusCommandOutcome;

use crate::GbaGameBoyPlayerJoybusCommand;

const GBA_GAME_BOY_PLAYER_RESPONSE_PACKET_LEN: usize = 5;
const GBA_GAME_BOY_PLAYER_STATUS_RESPONSE_LEN: usize = 3;
const GBA_GAME_BOY_PLAYER_RECEIVE_RESPONSE_LEN: usize = 1;
const GBA_GAME_BOY_PLAYER_STATUS_HEADER: [u8; 2] = [0x00, 0x04];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaGameBoyPlayerJoybusResponse {
    Status { status: u8 },
    ReceiveStatus { status: u8 },
    TransferData { transmit_data: u32, status: u8 },
}

impl GbaGameBoyPlayerJoybusResponse {
    pub fn from_serial_joybus_command_outcome(
        command: GbaGameBoyPlayerJoybusCommand,
        outcome: GbaSerialJoybusCommandOutcome,
    ) -> Result<Self, DolrusError> {
        Self::decode(command, outcome.response_bytes())
    }

    pub const fn response_len(self) -> usize {
        match self {
            Self::Status { .. } => GBA_GAME_BOY_PLAYER_STATUS_RESPONSE_LEN,
            Self::ReceiveStatus { .. } => GBA_GAME_BOY_PLAYER_RECEIVE_RESPONSE_LEN,
            Self::TransferData { .. } => GBA_GAME_BOY_PLAYER_RESPONSE_PACKET_LEN,
        }
    }

    pub fn encode(self) -> ([u8; GBA_GAME_BOY_PLAYER_RESPONSE_PACKET_LEN], usize) {
        let mut encoded_bytes = [0; GBA_GAME_BOY_PLAYER_RESPONSE_PACKET_LEN];
        match self {
            Self::Status { status } => {
                encoded_bytes[..2].copy_from_slice(&GBA_GAME_BOY_PLAYER_STATUS_HEADER);
                encoded_bytes[2] = status;
            }
            Self::ReceiveStatus { status } => {
                encoded_bytes[0] = status;
            }
            Self::TransferData { transmit_data, status } => {
                encoded_bytes[..4].copy_from_slice(&transmit_data.to_le_bytes());
                encoded_bytes[4] = status;
            }
        }

        (encoded_bytes, self.response_len())
    }

    pub fn decode(
        command: GbaGameBoyPlayerJoybusCommand,
        response_bytes: &[u8],
    ) -> Result<Self, DolrusError> {
        match command {
            GbaGameBoyPlayerJoybusCommand::Poll | GbaGameBoyPlayerJoybusCommand::Reset => Self::decode_status_response(response_bytes),
            GbaGameBoyPlayerJoybusCommand::Receive { .. } => Self::decode_receive_response(response_bytes),
            GbaGameBoyPlayerJoybusCommand::Transfer => Self::decode_transfer_response(response_bytes),
        }
    }

    fn decode_status_response(response_bytes: &[u8]) -> Result<Self, DolrusError> {
        if response_bytes.len() != GBA_GAME_BOY_PLAYER_STATUS_RESPONSE_LEN {
            return Err(DolrusError::new(format!(
                "game boy player status responses must contain {GBA_GAME_BOY_PLAYER_STATUS_RESPONSE_LEN} bytes, but {} were provided",
                response_bytes.len()
            )));
        }
        if response_bytes[..2] != GBA_GAME_BOY_PLAYER_STATUS_HEADER {
            return Err(DolrusError::new(format!(
                "game boy player status responses must start with {:02X?}, but {:02X?} was returned",
                GBA_GAME_BOY_PLAYER_STATUS_HEADER,
                &response_bytes[..2]
            )));
        }

        Ok(Self::Status { status: response_bytes[2] })
    }

    fn decode_receive_response(response_bytes: &[u8]) -> Result<Self, DolrusError> {
        if response_bytes.len() != GBA_GAME_BOY_PLAYER_RECEIVE_RESPONSE_LEN {
            return Err(DolrusError::new(format!(
                "game boy player receive responses must contain {GBA_GAME_BOY_PLAYER_RECEIVE_RESPONSE_LEN} byte, but {} were provided",
                response_bytes.len()
            )));
        }

        Ok(Self::ReceiveStatus { status: response_bytes[0] })
    }

    fn decode_transfer_response(response_bytes: &[u8]) -> Result<Self, DolrusError> {
        if response_bytes.len() != GBA_GAME_BOY_PLAYER_RESPONSE_PACKET_LEN {
            return Err(DolrusError::new(format!(
                "game boy player transfer responses must contain {GBA_GAME_BOY_PLAYER_RESPONSE_PACKET_LEN} bytes, but {} were provided",
                response_bytes.len()
            )));
        }

        Ok(Self::TransferData {
            transmit_data: u32::from_le_bytes([
                response_bytes[0],
                response_bytes[1],
                response_bytes[2],
                response_bytes[3],
            ]),
            status: response_bytes[4],
        })
    }
}
