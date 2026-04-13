use common_errors::DolrusError;

pub const GAMECUBE_IPL_BI2_DISC_OFFSET_BYTES: usize = 0x440;
pub const GAMECUBE_IPL_BI2_BYTE_COUNT: usize = 0x2000;
const GAMECUBE_IPL_BI2_REQUIRED_DISC_BYTE_COUNT: usize = GAMECUBE_IPL_BI2_DISC_OFFSET_BYTES + GAMECUBE_IPL_BI2_BYTE_COUNT;
const GAMECUBE_IPL_BI2_MAIN_RAM_ADDRESS: u32 = 0x817F_DF80;
const GAMECUBE_IPL_BI2_SIMULATED_MEMORY_SIZE_OFFSET: usize = 0x04;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameCubeIplBi2Block {
    bytes: [u8; GAMECUBE_IPL_BI2_BYTE_COUNT],
}

impl GameCubeIplBi2Block {
    pub const fn new(bytes: [u8; GAMECUBE_IPL_BI2_BYTE_COUNT]) -> Self {
        Self { bytes }
    }

    pub fn from_disc_bytes(disc_bytes: &[u8]) -> Result<Self, DolrusError> {
        if disc_bytes.len() < GAMECUBE_IPL_BI2_REQUIRED_DISC_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gamecube ipl bi2 block requires at least {GAMECUBE_IPL_BI2_REQUIRED_DISC_BYTE_COUNT} disc bytes but the disc image only provided {}",
                disc_bytes.len()
            )));
        }

        let mut bi2_bytes = [0u8; GAMECUBE_IPL_BI2_BYTE_COUNT];
        bi2_bytes.copy_from_slice(&disc_bytes[GAMECUBE_IPL_BI2_DISC_OFFSET_BYTES..GAMECUBE_IPL_BI2_REQUIRED_DISC_BYTE_COUNT]);

        Ok(Self::new(bi2_bytes))
    }

    pub const fn main_ram_address(&self) -> u32 {
        GAMECUBE_IPL_BI2_MAIN_RAM_ADDRESS
    }

    pub const fn simulated_memory_size_bytes(&self) -> u32 {
        u32::from_be_bytes([
            self.bytes[GAMECUBE_IPL_BI2_SIMULATED_MEMORY_SIZE_OFFSET],
            self.bytes[GAMECUBE_IPL_BI2_SIMULATED_MEMORY_SIZE_OFFSET + 1],
            self.bytes[GAMECUBE_IPL_BI2_SIMULATED_MEMORY_SIZE_OFFSET + 2],
            self.bytes[GAMECUBE_IPL_BI2_SIMULATED_MEMORY_SIZE_OFFSET + 3],
        ])
    }

    pub const fn bytes(&self) -> &[u8; GAMECUBE_IPL_BI2_BYTE_COUNT] {
        &self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::{GAMECUBE_IPL_BI2_BYTE_COUNT, GAMECUBE_IPL_BI2_DISC_OFFSET_BYTES, GAMECUBE_IPL_BI2_REQUIRED_DISC_BYTE_COUNT, GameCubeIplBi2Block};

    #[test]
    fn copies_the_disc_bi2_window_and_reports_its_runtime_details() {
        let mut disc_bytes = vec![0u8; GAMECUBE_IPL_BI2_REQUIRED_DISC_BYTE_COUNT + 0x20];
        let mut expected_bi2_bytes = std::array::from_fn(|byte_index| (byte_index % u8::MAX as usize) as u8);
        expected_bi2_bytes[0x04..0x08].copy_from_slice(&0x0180_0000u32.to_be_bytes());
        disc_bytes[GAMECUBE_IPL_BI2_DISC_OFFSET_BYTES..GAMECUBE_IPL_BI2_REQUIRED_DISC_BYTE_COUNT].copy_from_slice(&expected_bi2_bytes);

        let bi2_block = GameCubeIplBi2Block::from_disc_bytes(&disc_bytes).unwrap();

        assert_eq!(bi2_block.main_ram_address(), 0x817F_DF80);
        assert_eq!(bi2_block.simulated_memory_size_bytes(), 0x0180_0000);
        assert_eq!(bi2_block.bytes(), &expected_bi2_bytes);
    }

    #[test]
    fn rejects_disc_images_smaller_than_the_bi2_window() {
        let build_error = GameCubeIplBi2Block::from_disc_bytes(&vec![0u8; GAMECUBE_IPL_BI2_REQUIRED_DISC_BYTE_COUNT - 1]).unwrap_err();

        assert_eq!(
            build_error.message(),
            "gamecube ipl bi2 block requires at least 9280 disc bytes but the disc image only provided 9279"
        );
    }

    #[test]
    fn reports_the_full_bi2_byte_count() {
        let bi2_block = GameCubeIplBi2Block::new([0; GAMECUBE_IPL_BI2_BYTE_COUNT]);

        assert_eq!(bi2_block.bytes().len(), 0x2000);
    }
}
