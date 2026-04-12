use common_crypto::DigestDescriptor;
use common_errors::DolrusError;
use common_filesystem::VirtualPath;

use crate::DiscHeader;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiscFormat {
    GameCubeOpticalDisc,
    WiiOpticalDisc,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiscLayout {
    pub source_path: VirtualPath,
    pub format: DiscFormat,
    pub digest: Option<DigestDescriptor>,
}

impl DiscLayout {
    pub fn new(
        source_path: VirtualPath,
        format: DiscFormat,
        digest: Option<DigestDescriptor>,
    ) -> Self {
        Self { source_path, format, digest }
    }

    pub fn from_disc_header_bytes(
        source_path: VirtualPath,
        digest: Option<DigestDescriptor>,
        disc_header_bytes: &[u8],
    ) -> Result<Self, DolrusError> {
        let disc_header = DiscHeader::parse(disc_header_bytes)?;
        Ok(Self::from_disc_header(source_path, digest, &disc_header))
    }

    pub fn from_disc_header(
        source_path: VirtualPath,
        digest: Option<DigestDescriptor>,
        disc_header: &DiscHeader,
    ) -> Self {
        Self::new(source_path, disc_header.format(), digest)
    }
}

#[cfg(test)]
mod tests {
    use common_crypto::{DigestAlgorithm, DigestDescriptor};
    use common_filesystem::VirtualPath;

    use super::{DiscFormat, DiscLayout};
    use crate::DISC_HEADER_REQUIRED_BYTE_COUNT;

    #[test]
    fn stores_disc_metadata() {
        let disc_layout = DiscLayout::new(
            VirtualPath::new("games/sample.iso"),
            DiscFormat::GameCubeOpticalDisc,
            Some(DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0xAB])),
        );

        assert_eq!(disc_layout.source_path.as_str(), "games/sample.iso");
        assert_eq!(disc_layout.format, DiscFormat::GameCubeOpticalDisc);
        assert!(disc_layout.digest.is_some());
    }

    #[test]
    fn detects_disc_format_from_disc_header_bytes() {
        let mut disc_header_bytes = [0u8; DISC_HEADER_REQUIRED_BYTE_COUNT];
        disc_header_bytes[0x18..0x1C].copy_from_slice(&0x5D1C_9EA3u32.to_be_bytes());

        let disc_layout = DiscLayout::from_disc_header_bytes(VirtualPath::new("games/sample.iso"), None, &disc_header_bytes).unwrap();

        assert_eq!(disc_layout.format, DiscFormat::WiiOpticalDisc);
    }

    #[test]
    fn reuses_disc_header_metadata_without_reparsing() {
        let mut disc_header_bytes = [0u8; DISC_HEADER_REQUIRED_BYTE_COUNT];
        disc_header_bytes[0x1C..0x20].copy_from_slice(&0xC233_9F3Du32.to_be_bytes());
        let disc_header = crate::DiscHeader::parse(&disc_header_bytes).unwrap();

        let disc_layout = DiscLayout::from_disc_header(VirtualPath::new("games/sample.gcm"), None, &disc_header);

        assert_eq!(disc_layout.format, DiscFormat::GameCubeOpticalDisc);
    }
}
