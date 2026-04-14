use common_errors::DolrusError;

pub const GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT: usize = 0x20;
const GAMECUBE_IPL_BOOT_HEADER_MAIN_RAM_ADDRESS: u32 = 0x8000_0000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameCubeIplBootHeaderBlock {
    bytes: [u8; GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT],
}

impl GameCubeIplBootHeaderBlock {
    pub const fn new(bytes: [u8; GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT]) -> Self {
        Self { bytes }
    }

    pub fn from_staged_bytes(bytes: &[u8]) -> Result<Self, DolrusError> {
        if bytes.len() != GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gamecube ipl boot header block requires exactly {GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT} staged bytes but the machine provided {}",
                bytes.len()
            )));
        }

        let mut staged_bytes = [0u8; GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT];
        staged_bytes.copy_from_slice(bytes);

        Ok(Self::new(staged_bytes))
    }

    pub fn from_disc_bytes(disc_bytes: &[u8]) -> Result<Self, DolrusError> {
        if disc_bytes.len() < GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gamecube ipl boot header block requires at least {GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT} disc bytes but the disc image only provided {}",
                disc_bytes.len()
            )));
        }

        let mut boot_header_bytes = [0u8; GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT];
        boot_header_bytes.copy_from_slice(&disc_bytes[..GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT]);

        Ok(Self::new(boot_header_bytes))
    }

    pub const fn main_ram_address(self) -> u32 {
        GAMECUBE_IPL_BOOT_HEADER_MAIN_RAM_ADDRESS
    }

    pub const fn bytes(&self) -> &[u8; GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT] {
        &self.bytes
    }

    pub fn validate_matches_retained_state(
        self,
        retained_block: Self,
    ) -> Result<Self, DolrusError> {
        if let Some((byte_offset, actual_byte, expected_byte)) = self
            .bytes()
            .iter()
            .zip(retained_block.bytes().iter())
            .enumerate()
            .find_map(|(byte_offset, (&actual_byte, &expected_byte))| (actual_byte != expected_byte).then_some((byte_offset, actual_byte, expected_byte)))
        {
            let byte_offset = u32::try_from(byte_offset)
                .map_err(|_| DolrusError::new(format!("gamecube machine IPL boot header byte offset {byte_offset} does not fit in u32")))?;
            let byte_address = self
                .main_ram_address()
                .checked_add(byte_offset)
                .ok_or_else(|| DolrusError::new("gamecube machine IPL boot header byte address overflowed from 0x80000000"))?;
            return Err(DolrusError::new(format!(
                "gamecube machine retained IPL boot header byte at 0x{byte_address:08X} has 0x{actual_byte:02X} but the retained typed handoff expects 0x{expected_byte:02X}"
            )));
        }

        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::{GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT, GameCubeIplBootHeaderBlock};

    #[test]
    fn copies_the_first_boot_header_bytes_from_the_disc_image() {
        let disc_bytes = (0..0x60)
            .map(|byte_index| byte_index as u8)
            .collect::<Vec<u8>>();
        let expected_boot_header_bytes: [u8; GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT] = std::array::from_fn(|byte_index| byte_index as u8);

        let boot_header_block = GameCubeIplBootHeaderBlock::from_disc_bytes(&disc_bytes).unwrap();

        assert_eq!(boot_header_block.main_ram_address(), 0x8000_0000);
        assert_eq!(boot_header_block.bytes(), &expected_boot_header_bytes);
    }

    #[test]
    fn rejects_disc_images_smaller_than_the_boot_header_window() {
        let build_error = GameCubeIplBootHeaderBlock::from_disc_bytes(&[0u8; GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT - 1]).unwrap_err();

        assert_eq!(
            build_error.message(),
            "gamecube ipl boot header block requires at least 32 disc bytes but the disc image only provided 31"
        );
    }

    #[test]
    fn rejects_staged_byte_slices_with_the_wrong_length() {
        let build_error = GameCubeIplBootHeaderBlock::from_staged_bytes(&[0u8; GAMECUBE_IPL_BOOT_HEADER_BYTE_COUNT - 1]).unwrap_err();

        assert_eq!(
            build_error.message(),
            "gamecube ipl boot header block requires exactly 32 staged bytes but the machine provided 31"
        );
    }

    #[test]
    fn rejects_retained_boot_header_drift() {
        let validation_error = GameCubeIplBootHeaderBlock::new([
            b'R', b'Z', b'L', b'E', b'0', b'1', 1, 2, 1, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xC2, 0x33, 0x9F, 0x3D,
        ])
        .validate_matches_retained_state(GameCubeIplBootHeaderBlock::new([
            b'G', b'Z', b'L', b'E', b'0', b'1', 1, 2, 1, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xC2, 0x33, 0x9F, 0x3D,
        ]))
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gamecube machine retained IPL boot header byte at 0x80000000 has 0x52 but the retained typed handoff expects 0x47"
        );
    }
}
