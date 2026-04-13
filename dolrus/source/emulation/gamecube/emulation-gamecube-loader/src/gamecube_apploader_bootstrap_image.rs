use common_errors::DolrusError;
use emulation_common_loader::validate_gc_wii_staged_entry_point;

use crate::GameCubeApploaderImage;

const GAMECUBE_APPLOADER_DISC_HEADER_BYTE_COUNT: usize = 0x20;
const GAMECUBE_APPLOADER_RAM_LOAD_ADDRESS: u32 = 0x8120_0000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameCubeApploaderBootstrapImage {
    load_address: u32,
    entry_point_address: u32,
    bytes: Vec<u8>,
}

impl GameCubeApploaderBootstrapImage {
    pub(crate) fn from_disc_image(apploader_image: &GameCubeApploaderImage) -> Result<Self, DolrusError> {
        let load_metadata = apploader_image.load_metadata();
        let total_byte_count = apploader_image.byte_count();
        let expected_total_byte_count = usize::try_from(load_metadata.total_byte_count()).map_err(|_| {
            DolrusError::new(format!(
                "gamecube apploader bootstrap image could not represent total apploader size {} as usize",
                load_metadata.total_byte_count()
            ))
        })?;
        if total_byte_count != expected_total_byte_count {
            return Err(DolrusError::new(format!(
                "gamecube apploader bootstrap image expected {} total bytes but disc image provided {}",
                expected_total_byte_count, total_byte_count
            )));
        }
        if total_byte_count < GAMECUBE_APPLOADER_DISC_HEADER_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gamecube apploader bootstrap image requires at least {GAMECUBE_APPLOADER_DISC_HEADER_BYTE_COUNT} bytes for the disc header but disc image only provided {total_byte_count}"
            )));
        }

        let expected_bootstrap_byte_count = usize::try_from(u64::from(load_metadata.code_size_bytes()) + u64::from(load_metadata.trailer_size_bytes()))
            .map_err(|_| {
                DolrusError::new(format!(
                    "gamecube apploader bootstrap image could not represent body-plus-trailer size {} as usize",
                    u64::from(load_metadata.code_size_bytes()) + u64::from(load_metadata.trailer_size_bytes())
                ))
            })?;
        let bootstrap_bytes = apploader_image.bytes()[GAMECUBE_APPLOADER_DISC_HEADER_BYTE_COUNT..].to_vec();
        if bootstrap_bytes.len() != expected_bootstrap_byte_count {
            return Err(DolrusError::new(format!(
                "gamecube apploader bootstrap image expected {} body-plus-trailer bytes but disc image provided {} after the header",
                expected_bootstrap_byte_count,
                bootstrap_bytes.len()
            )));
        }
        validate_gc_wii_staged_entry_point(
            "gamecube apploader bootstrap image",
            "apploader image",
            GAMECUBE_APPLOADER_RAM_LOAD_ADDRESS,
            bootstrap_bytes.len(),
            load_metadata.entry_point_address(),
        )?;

        Ok(Self {
            load_address: GAMECUBE_APPLOADER_RAM_LOAD_ADDRESS,
            entry_point_address: load_metadata.entry_point_address(),
            bytes: bootstrap_bytes,
        })
    }

    pub const fn load_address(&self) -> u32 {
        self.load_address
    }

    pub const fn entry_point_address(&self) -> u32 {
        self.entry_point_address
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn byte_count(&self) -> usize {
        self.bytes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::GameCubeApploaderBootstrapImage;
    use crate::{GameCubeApploaderImage, GameCubeApploaderLoadMetadata};

    #[test]
    fn strips_the_disc_header_and_reports_the_ram_staging_address() {
        let apploader_image = GameCubeApploaderImage::new(
            GameCubeApploaderLoadMetadata::new(
                0x2440,
                [
                    b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
                ],
                0x8120_0000,
                0x1800,
                0x80,
                0x18A0,
            ),
            build_apploader_disc_image_bytes(),
        );

        let bootstrap_image = GameCubeApploaderBootstrapImage::from_disc_image(&apploader_image).unwrap();

        assert_eq!(bootstrap_image.load_address(), 0x8120_0000);
        assert_eq!(bootstrap_image.entry_point_address(), 0x8120_0000);
        assert_eq!(bootstrap_image.byte_count(), 0x1880);
        assert_eq!(
            &bootstrap_image.bytes()[..0x20],
            &[
                0x3C, 0xE0, 0x81, 0x20, 0x60, 0xE7, 0x00, 0x40, 0x3D, 0x00, 0x81, 0x20, 0x61, 0x08, 0x00, 0x60, 0x3D, 0x20, 0x81, 0x20, 0x61, 0x29, 0x00, 0xA0,
                0x90, 0xE3, 0x00, 0x00, 0x91, 0x04, 0x00, 0x00,
            ]
        );
        assert_eq!(&bootstrap_image.bytes()[0x20..0x24], &[0x91, 0x25, 0x00, 0x00]);
        assert_eq!(&bootstrap_image.bytes()[0x24..0x28], &[0x4E, 0x80, 0x00, 0x20]);
        assert_eq!(&bootstrap_image.bytes()[0x40..0x44], &[0x4E, 0x80, 0x00, 0x20]);
    }

    #[test]
    fn rejects_disc_images_smaller_than_the_apploader_header() {
        let apploader_image = GameCubeApploaderImage::new(
            GameCubeApploaderLoadMetadata::new(
                0x2440,
                [
                    b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
                ],
                0x8120_0000,
                0x10,
                0,
                0x10,
            ),
            vec![0xAA; 0x10],
        );

        let build_error = GameCubeApploaderBootstrapImage::from_disc_image(&apploader_image).unwrap_err();

        assert_eq!(
            build_error.message(),
            "gamecube apploader bootstrap image requires at least 32 bytes for the disc header but disc image only provided 16"
        );
    }

    #[test]
    fn rejects_entry_points_outside_the_staged_apploader_bytes() {
        let apploader_image = GameCubeApploaderImage::new(
            GameCubeApploaderLoadMetadata::new(
                0x2440,
                [
                    b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
                ],
                0x8120_1880,
                0x1800,
                0x80,
                0x18A0,
            ),
            build_apploader_disc_image_bytes(),
        );

        let build_error = GameCubeApploaderBootstrapImage::from_disc_image(&apploader_image).unwrap_err();

        assert_eq!(
            build_error.message(),
            "gamecube apploader bootstrap image entry point 0x81201880 falls outside staged apploader image 0x81200000..0x81201880"
        );
    }

    fn build_apploader_disc_image_bytes() -> Vec<u8> {
        let mut apploader_disc_image_bytes = vec![0u8; 0x18A0];
        for apploader_byte_index in 0x20..0x1820 {
            apploader_disc_image_bytes[apploader_byte_index] = ((apploader_byte_index - 0x20) % u8::MAX as usize) as u8;
        }
        for (trailer_byte_index, trailer_byte) in apploader_disc_image_bytes[0x1820..0x18A0]
            .iter_mut()
            .enumerate()
        {
            *trailer_byte = 0xC0 | ((trailer_byte_index % 0x20) as u8);
        }

        for (instruction_offset, instruction_word) in [
            (0x00usize, 0x3CE0_8120u32),
            (0x04, 0x60E7_0040),
            (0x08, 0x3D00_8120),
            (0x0C, 0x6108_0060),
            (0x10, 0x3D20_8120),
            (0x14, 0x6129_00A0),
            (0x18, 0x90E3_0000),
            (0x1C, 0x9104_0000),
            (0x20, 0x9125_0000),
            (0x24, 0x4E80_0020),
            (0x40, 0x4E80_0020),
            (0x60, 0x3CC0_8000),
            (0x64, 0x60C6_3100),
            (0x68, 0x90C3_0000),
            (0x6C, 0x38E0_0030),
            (0x70, 0x90E4_0000),
            (0x74, 0x3900_0C00),
            (0x78, 0x9105_0000),
            (0x7C, 0x3D20_8000),
            (0x80, 0x6129_4004),
            (0x84, 0x3D40_8120),
            (0x88, 0x614A_0098),
            (0x8C, 0x9149_0000),
            (0x90, 0x3860_0001),
            (0x94, 0x4E80_0020),
            (0x98, 0x3860_0000),
            (0x9C, 0x4E80_0020),
            (0xA0, 0x3C60_8000),
            (0xA4, 0x6063_3100),
            (0xA8, 0x4E80_0020),
        ]
        .into_iter()
        {
            let body_instruction_offset = 0x20 + instruction_offset;
            apploader_disc_image_bytes[body_instruction_offset..body_instruction_offset + 4].copy_from_slice(&instruction_word.to_be_bytes());
        }

        apploader_disc_image_bytes
    }
}
