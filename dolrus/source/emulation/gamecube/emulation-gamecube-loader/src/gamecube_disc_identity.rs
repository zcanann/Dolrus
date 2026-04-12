use common_errors::DolrusError;
use emulation_common_disc::{DiscFormat, DiscHeader};

const GAME_CODE_BYTE_COUNT: usize = 3;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameCubeDiscIdentity {
    disc_id_text: String,
    game_code: String,
    region_code: char,
    maker_code: String,
}

impl GameCubeDiscIdentity {
    pub fn from_disc_header(disc_header: &DiscHeader) -> Result<Self, DolrusError> {
        if disc_header.format() != DiscFormat::GameCubeOpticalDisc {
            return Err(DolrusError::new("gamecube disc identity requires a GameCube optical disc header"));
        }

        let disc_id_bytes = disc_header.disc_id_bytes();
        Ok(Self {
            disc_id_text: disc_header.disc_id_text(),
            game_code: String::from_utf8_lossy(&disc_id_bytes[..GAME_CODE_BYTE_COUNT]).into_owned(),
            region_code: char::from(disc_id_bytes[GAME_CODE_BYTE_COUNT]),
            maker_code: String::from_utf8_lossy(&disc_id_bytes[GAME_CODE_BYTE_COUNT + 1..]).into_owned(),
        })
    }

    pub fn disc_id_text(&self) -> &str {
        &self.disc_id_text
    }

    pub fn game_code(&self) -> &str {
        &self.game_code
    }

    pub const fn region_code(&self) -> char {
        self.region_code
    }

    pub fn maker_code(&self) -> &str {
        &self.maker_code
    }
}

#[cfg(test)]
mod tests {
    use emulation_common_disc::{DISC_HEADER_REQUIRED_BYTE_COUNT, DiscFormat, DiscHeader};

    use super::GameCubeDiscIdentity;

    #[test]
    fn parses_gamecube_disc_identity_from_disc_id() {
        let disc_header = DiscHeader::parse(&build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01")).unwrap();

        let disc_identity = GameCubeDiscIdentity::from_disc_header(&disc_header).unwrap();

        assert_eq!(disc_identity.disc_id_text(), "GZLE01");
        assert_eq!(disc_identity.game_code(), "GZL");
        assert_eq!(disc_identity.region_code(), 'E');
        assert_eq!(disc_identity.maker_code(), "01");
    }

    #[test]
    fn rejects_non_gamecube_disc_headers() {
        let disc_header = DiscHeader::parse(&build_disc_header_bytes(DiscFormat::WiiOpticalDisc, *b"RMGE01")).unwrap();

        let disc_identity_error = GameCubeDiscIdentity::from_disc_header(&disc_header).unwrap_err();

        assert_eq!(disc_identity_error.message(), "gamecube disc identity requires a GameCube optical disc header");
    }

    fn build_disc_header_bytes(
        format: DiscFormat,
        disc_id_bytes: [u8; 6],
    ) -> [u8; DISC_HEADER_REQUIRED_BYTE_COUNT] {
        let mut disc_header_bytes = [0u8; DISC_HEADER_REQUIRED_BYTE_COUNT];
        disc_header_bytes[..disc_id_bytes.len()].copy_from_slice(&disc_id_bytes);
        match format {
            DiscFormat::GameCubeOpticalDisc => {
                disc_header_bytes[0x1C..0x20].copy_from_slice(&0xC233_9F3Du32.to_be_bytes());
            }
            DiscFormat::WiiOpticalDisc => {
                disc_header_bytes[0x18..0x1C].copy_from_slice(&0x5D1C_9EA3u32.to_be_bytes());
            }
        }
        disc_header_bytes
    }
}
