use common_errors::DolrusError;

use crate::{WiiApploaderLoadMetadata, WiiPartitionDataImage};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WiiApploaderImage {
    load_metadata: WiiApploaderLoadMetadata,
    bytes: Vec<u8>,
}

impl WiiApploaderImage {
    pub(crate) fn new(
        load_metadata: WiiApploaderLoadMetadata,
        bytes: Vec<u8>,
    ) -> Self {
        Self { load_metadata, bytes }
    }

    pub const fn load_metadata(&self) -> WiiApploaderLoadMetadata {
        self.load_metadata
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn byte_count(&self) -> usize {
        self.bytes.len()
    }

    pub(crate) fn from_partition_data_image(
        partition_data_image: &WiiPartitionDataImage,
        load_metadata: WiiApploaderLoadMetadata,
    ) -> Result<Self, DolrusError> {
        Ok(Self::new(
            load_metadata,
            partition_data_image
                .read_bytes(load_metadata.offset_bytes(), load_metadata.total_byte_count())?
                .to_vec(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::WiiApploaderImage;
    use crate::WiiPartitionDataImage;
    use crate::wii_synthetic_disc_fixture::{
        WiiEncryptedPartitionBootMetadataFixture, build_standard_apploader_disc_image_bytes, build_standard_apploader_load_metadata,
    };

    #[test]
    fn reports_loaded_apploader_byte_count() {
        let image = WiiApploaderImage::new(build_standard_apploader_load_metadata(), build_standard_apploader_disc_image_bytes());

        assert_eq!(image.byte_count(), 0x18A0);
        assert_eq!(
            &image.bytes()[..0x20],
            &[
                b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0, 0x81, 0x20, 0x00, 0x00, 0x00, 0x00, 0x18, 0x00, 0x00, 0x00, 0x00,
                0x80, 0, 0, 0, 0,
            ]
        );
        assert_eq!(image.load_metadata().entry_point_address(), 0x8120_0000);
    }

    #[test]
    fn reads_an_apploader_image_back_from_a_decrypted_partition_image() {
        let partition_data_image = WiiPartitionDataImage::new(
            WiiEncryptedPartitionBootMetadataFixture::new([0x42; 16], [0x24; 16], 0x0001_0000_524D_4745, 1).build_partition_user_data_bytes(),
        );

        let image = WiiApploaderImage::from_partition_data_image(&partition_data_image, build_standard_apploader_load_metadata()).unwrap();

        assert_eq!(image.byte_count(), 0x18A0);
        assert_eq!(image.bytes(), &build_standard_apploader_disc_image_bytes());
    }
}
