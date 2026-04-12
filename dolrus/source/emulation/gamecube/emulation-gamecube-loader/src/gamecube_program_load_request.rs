use common_crypto::DigestDescriptor;
use common_filesystem::VirtualPath;
use emulation_common_loader::GcWiiOpticalDiscLoadRequest;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameCubeProgramLoadRequest<'a> {
    disc_source_path: VirtualPath,
    disc_bytes: &'a [u8],
    digest: Option<DigestDescriptor>,
    ipl_source_path: Option<VirtualPath>,
    ipl_bytes: Option<&'a [u8]>,
}

impl<'a> GameCubeProgramLoadRequest<'a> {
    pub fn new(
        disc_source_path: VirtualPath,
        disc_bytes: &'a [u8],
    ) -> Self {
        Self {
            disc_source_path,
            disc_bytes,
            digest: None,
            ipl_source_path: None,
            ipl_bytes: None,
        }
    }

    pub fn with_digest(
        self,
        digest: DigestDescriptor,
    ) -> Self {
        Self { digest: Some(digest), ..self }
    }

    pub fn with_ipl_bytes(
        self,
        ipl_source_path: VirtualPath,
        ipl_bytes: &'a [u8],
    ) -> Self {
        Self {
            ipl_source_path: Some(ipl_source_path),
            ipl_bytes: Some(ipl_bytes),
            ..self
        }
    }

    pub const fn disc_source_path(&self) -> &VirtualPath {
        &self.disc_source_path
    }

    pub const fn disc_bytes(&self) -> &'a [u8] {
        self.disc_bytes
    }

    pub const fn digest(&self) -> Option<&DigestDescriptor> {
        self.digest.as_ref()
    }

    pub const fn ipl_source_path(&self) -> Option<&VirtualPath> {
        self.ipl_source_path.as_ref()
    }

    pub const fn ipl_bytes(&self) -> Option<&'a [u8]> {
        self.ipl_bytes
    }

    pub fn to_optical_disc_load_request(&self) -> GcWiiOpticalDiscLoadRequest<'a> {
        let optical_disc_load_request = GcWiiOpticalDiscLoadRequest::new(self.disc_source_path.clone(), self.disc_bytes);
        match self.digest.clone() {
            Some(digest) => optical_disc_load_request.with_digest(digest),
            None => optical_disc_load_request,
        }
    }
}

#[cfg(test)]
mod tests {
    use common_crypto::{DigestAlgorithm, DigestDescriptor};
    use common_filesystem::VirtualPath;

    use super::GameCubeProgramLoadRequest;

    #[test]
    fn stores_disc_and_optional_ipl_media() {
        let disc_bytes = [0xAB; 96];
        let ipl_bytes = [0xCD; 32];
        let load_request = GameCubeProgramLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes)
            .with_digest(DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0x12, 0x34]))
            .with_ipl_bytes(VirtualPath::new("firmware/gc-ipl.bin"), &ipl_bytes);

        assert_eq!(load_request.disc_source_path().as_str(), "games/zelda.gcm");
        assert_eq!(load_request.disc_bytes(), &disc_bytes);
        assert_eq!(load_request.digest(), Some(&DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0x12, 0x34])));
        assert_eq!(load_request.ipl_source_path().unwrap().as_str(), "firmware/gc-ipl.bin");
        assert_eq!(load_request.ipl_bytes(), Some(ipl_bytes.as_slice()));
    }
}
