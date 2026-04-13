use common_errors::DolrusError;

use crate::GameCubeIplImage;

const GAMECUBE_IPL_HEADER_BYTE_COUNT: usize = 0x100;
const GAMECUBE_IPL_BOOTSTRAP_LOAD_ADDRESS: u32 = 0x8130_0000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameCubeIplBootstrapImage {
    bytes: Vec<u8>,
}

impl GameCubeIplBootstrapImage {
    pub(crate) fn from_ipl_image(ipl_image: &GameCubeIplImage) -> Result<Self, DolrusError> {
        if ipl_image.byte_count() <= GAMECUBE_IPL_HEADER_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gamecube ipl bootstrap image requires more than {GAMECUBE_IPL_HEADER_BYTE_COUNT} bytes so the BS2 body exists but the IPL dump only provided {}",
                ipl_image.byte_count()
            )));
        }

        let mut bytes = ipl_image.bytes()[GAMECUBE_IPL_HEADER_BYTE_COUNT..].to_vec();
        descramble_ipl_bootstrap_bytes(&mut bytes);

        Ok(Self { bytes })
    }

    pub const fn load_address(&self) -> u32 {
        GAMECUBE_IPL_BOOTSTRAP_LOAD_ADDRESS
    }

    pub const fn entry_point_address(&self) -> u32 {
        GAMECUBE_IPL_BOOTSTRAP_LOAD_ADDRESS
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn byte_count(&self) -> usize {
        self.bytes.len()
    }
}

fn descramble_ipl_bootstrap_bytes(bytes: &mut [u8]) {
    let mut accumulator = 0u8;
    let mut accumulated_bit_count = 0u8;
    let mut t_state = 0x2953u16;
    let mut u_state = 0xD9C2u16;
    let mut v_state = 0x3FF1u16;
    let mut x_state = 1u8;

    for bootstrap_byte in bytes.iter_mut() {
        for _ in 0..8 {
            let t_low_bit = (t_state & 1) as u8;
            let t_next_bit = ((t_state >> 1) & 1) as u8;
            let u_low_bit = (u_state & 1) as u8;
            let u_next_bit = ((u_state >> 1) & 1) as u8;
            let v_low_bit = (v_state & 1) as u8;

            x_state ^= t_next_bit ^ v_low_bit;
            x_state ^= u_low_bit | u_next_bit;
            x_state ^= ((t_low_bit ^ u_next_bit ^ v_low_bit) & (t_low_bit ^ u_low_bit)) & 1;

            if t_low_bit == u_low_bit {
                v_state >>= 1;
                if v_low_bit != 0 {
                    v_state ^= 0xB3D0;
                }
            }

            if t_low_bit == 0 {
                u_state >>= 1;
                if u_low_bit != 0 {
                    u_state ^= 0xFB10;
                }
            }

            t_state >>= 1;
            if t_low_bit != 0 {
                t_state ^= 0xA740;
            }

            accumulated_bit_count += 1;
            accumulator = (accumulator << 1) | x_state;
        }

        if accumulated_bit_count == 8 {
            *bootstrap_byte ^= accumulator;
            accumulated_bit_count = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use common_filesystem::VirtualPath;

    use super::GameCubeIplBootstrapImage;
    use crate::{GameCubeIplImage, GameCubeIplLoadMetadata};

    #[test]
    fn descrambles_the_bs2_body_and_exposes_the_staged_boot_address() {
        let expected_bootstrap_bytes = (0..0x100)
            .map(|byte_index| byte_index as u8)
            .collect::<Vec<u8>>();
        let ipl_image = GameCubeIplImage::new(
            GameCubeIplLoadMetadata::new(VirtualPath::new("firmware/gc-ipl.bin"), 0x200),
            build_raw_ipl_dump_bytes(&expected_bootstrap_bytes),
        );

        let bootstrap_image = GameCubeIplBootstrapImage::from_ipl_image(&ipl_image).unwrap();

        assert_eq!(bootstrap_image.load_address(), 0x8130_0000);
        assert_eq!(bootstrap_image.entry_point_address(), 0x8130_0000);
        assert_eq!(bootstrap_image.byte_count(), expected_bootstrap_bytes.len());
        assert_eq!(bootstrap_image.bytes(), expected_bootstrap_bytes);
    }

    #[test]
    fn rejects_ipl_images_without_any_bs2_body_bytes() {
        let ipl_image = GameCubeIplImage::new(GameCubeIplLoadMetadata::new(VirtualPath::new("firmware/gc-ipl.bin"), 0x100), vec![0xAA; 0x100]);

        let build_error = GameCubeIplBootstrapImage::from_ipl_image(&ipl_image).unwrap_err();

        assert_eq!(
            build_error.message(),
            "gamecube ipl bootstrap image requires more than 256 bytes so the BS2 body exists but the IPL dump only provided 256"
        );
    }

    fn build_raw_ipl_dump_bytes(expected_bootstrap_bytes: &[u8]) -> Vec<u8> {
        let mut raw_ipl_dump_bytes = vec![0xAA; 0x100];
        let mut encrypted_bootstrap_bytes = expected_bootstrap_bytes.to_vec();
        super::descramble_ipl_bootstrap_bytes(&mut encrypted_bootstrap_bytes);
        raw_ipl_dump_bytes.extend_from_slice(&encrypted_bootstrap_bytes);
        raw_ipl_dump_bytes
    }
}
