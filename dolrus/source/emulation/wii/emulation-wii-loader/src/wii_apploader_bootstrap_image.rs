use common_errors::DolrusError;

use crate::WiiApploaderImage;

const WII_APPLOADER_DISC_HEADER_BYTE_COUNT: usize = 0x20;
const WII_APPLOADER_RAM_LOAD_ADDRESS: u32 = 0x8120_0000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WiiApploaderBootstrapImage {
    load_address: u32,
    entry_point_address: u32,
    bytes: Vec<u8>,
}

impl WiiApploaderBootstrapImage {
    pub(crate) fn from_disc_image(apploader_image: &WiiApploaderImage) -> Result<Self, DolrusError> {
        let load_metadata = apploader_image.load_metadata();
        let total_byte_count = apploader_image.byte_count();
        let expected_total_byte_count = usize::try_from(load_metadata.total_byte_count()).map_err(|_| {
            DolrusError::new(format!(
                "wii apploader bootstrap image could not represent total apploader size {} as usize",
                load_metadata.total_byte_count()
            ))
        })?;
        if total_byte_count != expected_total_byte_count {
            return Err(DolrusError::new(format!(
                "wii apploader bootstrap image expected {} total bytes but disc image provided {}",
                expected_total_byte_count, total_byte_count
            )));
        }
        if total_byte_count < WII_APPLOADER_DISC_HEADER_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "wii apploader bootstrap image requires at least {WII_APPLOADER_DISC_HEADER_BYTE_COUNT} bytes for the disc header but disc image only provided {total_byte_count}"
            )));
        }

        let expected_bootstrap_byte_count = usize::try_from(u64::from(load_metadata.code_size_bytes()) + u64::from(load_metadata.trailer_size_bytes()))
            .map_err(|_| {
                DolrusError::new(format!(
                    "wii apploader bootstrap image could not represent body-plus-trailer size {} as usize",
                    u64::from(load_metadata.code_size_bytes()) + u64::from(load_metadata.trailer_size_bytes())
                ))
            })?;
        let bootstrap_bytes = apploader_image.bytes()[WII_APPLOADER_DISC_HEADER_BYTE_COUNT..].to_vec();
        if bootstrap_bytes.len() != expected_bootstrap_byte_count {
            return Err(DolrusError::new(format!(
                "wii apploader bootstrap image expected {} body-plus-trailer bytes but disc image provided {} after the header",
                expected_bootstrap_byte_count,
                bootstrap_bytes.len()
            )));
        }

        Ok(Self {
            load_address: WII_APPLOADER_RAM_LOAD_ADDRESS,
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
    use super::WiiApploaderBootstrapImage;
    use crate::{WiiApploaderImage, WiiApploaderLoadMetadata};

    #[test]
    fn strips_the_disc_header_and_reports_the_ram_staging_address() {
        let apploader_image = WiiApploaderImage::new(
            WiiApploaderLoadMetadata::new(
                0x2440,
                0x72440,
                [
                    b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
                ],
                0x8123_4560,
                0x1800,
                0x80,
                0x18A0,
            ),
            (0..0x18A0).map(|byte_index| byte_index as u8).collect(),
        );

        let bootstrap_image = WiiApploaderBootstrapImage::from_disc_image(&apploader_image).unwrap();

        assert_eq!(bootstrap_image.load_address(), 0x8120_0000);
        assert_eq!(bootstrap_image.entry_point_address(), 0x8123_4560);
        assert_eq!(bootstrap_image.byte_count(), 0x1880);
        assert_eq!(bootstrap_image.bytes()[0], 0x20);
        assert_eq!(bootstrap_image.bytes()[0x187F], 0x9F);
    }

    #[test]
    fn rejects_disc_images_smaller_than_the_apploader_header() {
        let apploader_image = WiiApploaderImage::new(
            WiiApploaderLoadMetadata::new(
                0x2440,
                0x72440,
                [
                    b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
                ],
                0x8123_4560,
                0x10,
                0,
                0x10,
            ),
            vec![0xAA; 0x10],
        );

        let build_error = WiiApploaderBootstrapImage::from_disc_image(&apploader_image).unwrap_err();

        assert_eq!(
            build_error.message(),
            "wii apploader bootstrap image requires at least 32 bytes for the disc header but disc image only provided 16"
        );
    }
}
