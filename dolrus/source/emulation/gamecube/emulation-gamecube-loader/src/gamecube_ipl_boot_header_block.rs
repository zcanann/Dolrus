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
}
