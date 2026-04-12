use common_crypto::DigestDescriptor;
use common_filesystem::VirtualPath;
use emulation_common_loader::GcWiiOpticalDiscLoadRequest;

use crate::WiiPartitionDecryptionKeys;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WiiProgramLoadRequest<'a> {
    disc_source_path: VirtualPath,
    disc_bytes: &'a [u8],
    digest: Option<DigestDescriptor>,
    partition_decryption_keys: Option<WiiPartitionDecryptionKeys>,
}

impl<'a> WiiProgramLoadRequest<'a> {
    pub fn new(
        disc_source_path: VirtualPath,
        disc_bytes: &'a [u8],
    ) -> Self {
        Self {
            disc_source_path,
            disc_bytes,
            digest: None,
            partition_decryption_keys: None,
        }
    }

    pub fn with_digest(
        self,
        digest: DigestDescriptor,
    ) -> Self {
        Self { digest: Some(digest), ..self }
    }

    pub fn with_partition_decryption_keys(
        self,
        partition_decryption_keys: WiiPartitionDecryptionKeys,
    ) -> Self {
        Self {
            partition_decryption_keys: Some(partition_decryption_keys),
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

    pub const fn partition_decryption_keys(&self) -> Option<&WiiPartitionDecryptionKeys> {
        self.partition_decryption_keys.as_ref()
    }

    pub(crate) fn to_optical_disc_load_request(&self) -> GcWiiOpticalDiscLoadRequest<'a> {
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

    use crate::WiiPartitionDecryptionKeys;

    use super::WiiProgramLoadRequest;

    #[test]
    fn stores_disc_media_optional_digest_and_partition_decryption_keys() {
        let disc_bytes = [0xAB; 96];
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), &disc_bytes)
            .with_digest(DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0x12, 0x34]))
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, [0x45; 16]));

        assert_eq!(load_request.disc_source_path().as_str(), "games/galaxy.iso");
        assert_eq!(load_request.disc_bytes(), &disc_bytes);
        assert_eq!(load_request.digest(), Some(&DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0x12, 0x34])));
        assert_eq!(
            load_request
                .partition_decryption_keys()
                .unwrap()
                .common_key_bytes_for_index(1),
            Some([0x45; 16])
        );
    }
}
