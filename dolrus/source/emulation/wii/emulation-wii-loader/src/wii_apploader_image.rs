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
    use crate::WiiApploaderLoadMetadata;

    #[test]
    fn reports_loaded_apploader_byte_count() {
        let image = WiiApploaderImage::new(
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
            vec![0xAA; 0x18A0],
        );

        assert_eq!(image.byte_count(), 0x18A0);
        assert_eq!(image.bytes()[0], 0xAA);
        assert_eq!(image.load_metadata().entry_point_address(), 0x8123_4560);
    }
}
