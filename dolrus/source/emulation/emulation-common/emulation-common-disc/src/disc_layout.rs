use common_crypto::digest_descriptor::DigestDescriptor;
use common_filesystem::virtual_path::VirtualPath;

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
}

#[cfg(test)]
mod tests {
    use common_crypto::digest_descriptor::{DigestAlgorithm, DigestDescriptor};
    use common_filesystem::virtual_path::VirtualPath;

    use super::{DiscFormat, DiscLayout};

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
}
