use crate::WiiApploaderLoadMetadata;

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
}

#[cfg(test)]
mod tests {
    use super::WiiApploaderImage;
    use crate::wii_synthetic_disc_fixture::{build_standard_apploader_disc_image_bytes, build_standard_apploader_load_metadata};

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
}
