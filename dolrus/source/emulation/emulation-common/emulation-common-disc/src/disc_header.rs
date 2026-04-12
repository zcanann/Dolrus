use common_errors::DolrusError;

use crate::DiscFormat;

const DISC_ID_BYTE_COUNT: usize = 6;
const DISC_HEADER_WII_MAGIC_OFFSET: usize = 0x18;
const DISC_HEADER_GAMECUBE_MAGIC_OFFSET: usize = 0x1C;
const DISC_HEADER_TITLE_OFFSET: usize = 0x20;
const DISC_HEADER_TITLE_BYTE_COUNT: usize = 0x40;
const WII_DISC_MAGIC: u32 = 0x5D1C_9EA3;
const GAMECUBE_DISC_MAGIC: u32 = 0xC233_9F3D;

pub const DISC_HEADER_REQUIRED_BYTE_COUNT: usize = DISC_HEADER_TITLE_OFFSET + DISC_HEADER_TITLE_BYTE_COUNT;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiscHeader {
    format: DiscFormat,
    disc_id_bytes: [u8; DISC_ID_BYTE_COUNT],
    disc_number: u8,
    disc_version: u8,
    audio_streaming_enabled: bool,
    streaming_buffer_size: u8,
    game_title_bytes: [u8; DISC_HEADER_TITLE_BYTE_COUNT],
}

impl DiscHeader {
    /// Parses the shared GC/Wii boot header bytes needed for early media validation and identification.
    pub fn parse(disc_header_bytes: &[u8]) -> Result<Self, DolrusError> {
        if disc_header_bytes.len() < DISC_HEADER_REQUIRED_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "disc header requires at least {DISC_HEADER_REQUIRED_BYTE_COUNT} bytes but received {}",
                disc_header_bytes.len()
            )));
        }

        let format = DiscFormat::detect_from_disc_header_bytes(disc_header_bytes)?;
        let mut disc_id_bytes = [0u8; DISC_ID_BYTE_COUNT];
        disc_id_bytes.copy_from_slice(&disc_header_bytes[..DISC_ID_BYTE_COUNT]);
        let mut game_title_bytes = [0u8; DISC_HEADER_TITLE_BYTE_COUNT];
        game_title_bytes.copy_from_slice(&disc_header_bytes[DISC_HEADER_TITLE_OFFSET..DISC_HEADER_TITLE_OFFSET + DISC_HEADER_TITLE_BYTE_COUNT]);

        Ok(Self {
            format,
            disc_id_bytes,
            disc_number: disc_header_bytes[0x06],
            disc_version: disc_header_bytes[0x07],
            audio_streaming_enabled: disc_header_bytes[0x08] != 0,
            streaming_buffer_size: disc_header_bytes[0x09],
            game_title_bytes,
        })
    }

    pub const fn format(&self) -> DiscFormat {
        self.format
    }

    pub const fn disc_id_bytes(&self) -> &[u8; DISC_ID_BYTE_COUNT] {
        &self.disc_id_bytes
    }

    pub fn disc_id_text(&self) -> String {
        String::from_utf8_lossy(&self.disc_id_bytes).into_owned()
    }

    pub const fn disc_number(&self) -> u8 {
        self.disc_number
    }

    pub const fn disc_version(&self) -> u8 {
        self.disc_version
    }

    pub const fn audio_streaming_enabled(&self) -> bool {
        self.audio_streaming_enabled
    }

    pub const fn streaming_buffer_size(&self) -> u8 {
        self.streaming_buffer_size
    }

    pub const fn game_title_bytes(&self) -> &[u8; DISC_HEADER_TITLE_BYTE_COUNT] {
        &self.game_title_bytes
    }

    pub fn game_title_text(&self) -> String {
        let zero_terminated_byte_count = self
            .game_title_bytes
            .iter()
            .position(|title_byte| *title_byte == 0)
            .unwrap_or(self.game_title_bytes.len());

        String::from_utf8_lossy(&self.game_title_bytes[..zero_terminated_byte_count]).into_owned()
    }
}

impl DiscFormat {
    pub fn detect_from_disc_header_bytes(disc_header_bytes: &[u8]) -> Result<Self, DolrusError> {
        if disc_header_bytes.len() < DISC_HEADER_REQUIRED_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "disc header requires at least {DISC_HEADER_REQUIRED_BYTE_COUNT} bytes but received {}",
                disc_header_bytes.len()
            )));
        }

        let wii_magic = read_big_endian_u32(disc_header_bytes, DISC_HEADER_WII_MAGIC_OFFSET);
        let gamecube_magic = read_big_endian_u32(disc_header_bytes, DISC_HEADER_GAMECUBE_MAGIC_OFFSET);

        match (wii_magic, gamecube_magic) {
            (WII_DISC_MAGIC, 0) => Ok(Self::WiiOpticalDisc),
            (0, GAMECUBE_DISC_MAGIC) => Ok(Self::GameCubeOpticalDisc),
            (WII_DISC_MAGIC, GAMECUBE_DISC_MAGIC) => Err(DolrusError::new("disc header contains both Wii and GameCube magic words")),
            _ => Err(DolrusError::new(format!(
                "disc header did not contain a recognized Wii or GameCube magic word at offsets 0x18/0x1C (found 0x{wii_magic:08X}/0x{gamecube_magic:08X})"
            ))),
        }
    }
}

fn read_big_endian_u32(
    disc_header_bytes: &[u8],
    byte_offset: usize,
) -> u32 {
    u32::from_be_bytes([
        disc_header_bytes[byte_offset],
        disc_header_bytes[byte_offset + 1],
        disc_header_bytes[byte_offset + 2],
        disc_header_bytes[byte_offset + 3],
    ])
}

#[cfg(test)]
mod tests {
    use crate::{DISC_HEADER_REQUIRED_BYTE_COUNT, DiscFormat, DiscHeader};

    #[test]
    fn parses_gamecube_disc_headers() {
        let disc_header = DiscHeader::parse(&build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker")).unwrap();

        assert_eq!(disc_header.format(), DiscFormat::GameCubeOpticalDisc);
        assert_eq!(disc_header.disc_id_bytes(), b"GZLE01");
        assert_eq!(disc_header.disc_id_text(), "GZLE01");
        assert_eq!(disc_header.disc_number(), 1);
        assert_eq!(disc_header.disc_version(), 2);
        assert!(disc_header.audio_streaming_enabled());
        assert_eq!(disc_header.streaming_buffer_size(), 4);
        assert_eq!(disc_header.game_title_text(), "The Wind Waker");
    }

    #[test]
    fn parses_wii_disc_headers() {
        let disc_header = DiscHeader::parse(&build_disc_header_bytes(DiscFormat::WiiOpticalDisc, *b"RMGE01", "Mario Galaxy")).unwrap();

        assert_eq!(disc_header.format(), DiscFormat::WiiOpticalDisc);
        assert_eq!(disc_header.disc_id_text(), "RMGE01");
        assert_eq!(disc_header.game_title_text(), "Mario Galaxy");
    }

    #[test]
    fn rejects_truncated_disc_headers() {
        let disc_header_error = DiscHeader::parse(&[0u8; DISC_HEADER_REQUIRED_BYTE_COUNT - 1]).unwrap_err();

        assert_eq!(disc_header_error.message(), "disc header requires at least 96 bytes but received 95");
    }

    #[test]
    fn rejects_disc_headers_with_no_known_magic_word() {
        let disc_header_error = DiscHeader::parse(&[0u8; DISC_HEADER_REQUIRED_BYTE_COUNT]).unwrap_err();

        assert_eq!(
            disc_header_error.message(),
            "disc header did not contain a recognized Wii or GameCube magic word at offsets 0x18/0x1C (found 0x00000000/0x00000000)"
        );
    }

    #[test]
    fn rejects_disc_headers_with_both_magic_words() {
        let mut disc_header_bytes = [0u8; DISC_HEADER_REQUIRED_BYTE_COUNT];
        disc_header_bytes[0x18..0x1C].copy_from_slice(&0x5D1C_9EA3u32.to_be_bytes());
        disc_header_bytes[0x1C..0x20].copy_from_slice(&0xC233_9F3Du32.to_be_bytes());

        let disc_header_error = DiscHeader::parse(&disc_header_bytes).unwrap_err();

        assert_eq!(disc_header_error.message(), "disc header contains both Wii and GameCube magic words");
    }

    fn build_disc_header_bytes(
        format: DiscFormat,
        disc_id_bytes: [u8; 6],
        game_title_text: &str,
    ) -> [u8; DISC_HEADER_REQUIRED_BYTE_COUNT] {
        let mut disc_header_bytes = [0u8; DISC_HEADER_REQUIRED_BYTE_COUNT];
        disc_header_bytes[..disc_id_bytes.len()].copy_from_slice(&disc_id_bytes);
        disc_header_bytes[0x06] = 1;
        disc_header_bytes[0x07] = 2;
        disc_header_bytes[0x08] = 1;
        disc_header_bytes[0x09] = 4;
        match format {
            DiscFormat::GameCubeOpticalDisc => {
                disc_header_bytes[0x1C..0x20].copy_from_slice(&0xC233_9F3Du32.to_be_bytes());
            }
            DiscFormat::WiiOpticalDisc => {
                disc_header_bytes[0x18..0x1C].copy_from_slice(&0x5D1C_9EA3u32.to_be_bytes());
            }
        }

        let game_title_bytes = game_title_text.as_bytes();
        disc_header_bytes[0x20..0x20 + game_title_bytes.len()].copy_from_slice(game_title_bytes);
        disc_header_bytes
    }
}
