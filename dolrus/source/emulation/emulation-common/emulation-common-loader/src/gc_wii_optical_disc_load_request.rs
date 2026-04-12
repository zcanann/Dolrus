use common_crypto::DigestDescriptor;
use common_filesystem::VirtualPath;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GcWiiOpticalDiscLoadRequest<'a> {
    source_path: VirtualPath,
    disc_bytes: &'a [u8],
    digest: Option<DigestDescriptor>,
}

impl<'a> GcWiiOpticalDiscLoadRequest<'a> {
    pub fn new(
        source_path: VirtualPath,
        disc_bytes: &'a [u8],
    ) -> Self {
        Self {
            source_path,
            disc_bytes,
            digest: None,
        }
    }

    pub fn with_digest(
        self,
        digest: DigestDescriptor,
    ) -> Self {
        Self { digest: Some(digest), ..self }
    }

    pub const fn source_path(&self) -> &VirtualPath {
        &self.source_path
    }

    pub const fn disc_bytes(&self) -> &'a [u8] {
        self.disc_bytes
    }

    pub const fn digest(&self) -> Option<&DigestDescriptor> {
        self.digest.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use common_crypto::{DigestAlgorithm, DigestDescriptor};
    use common_filesystem::VirtualPath;

    use super::GcWiiOpticalDiscLoadRequest;

    #[test]
    fn stores_disc_load_request_metadata() {
        let disc_bytes = [0xAA; 128];
        let load_request = GcWiiOpticalDiscLoadRequest::new(VirtualPath::new("games/zelda.iso"), &disc_bytes)
            .with_digest(DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0x12, 0x34]));

        assert_eq!(load_request.source_path().as_str(), "games/zelda.iso");
        assert_eq!(load_request.disc_bytes(), &disc_bytes);
        assert_eq!(load_request.digest(), Some(&DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0x12, 0x34])));
    }
}
