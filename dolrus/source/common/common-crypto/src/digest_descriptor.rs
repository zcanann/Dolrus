#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DigestAlgorithm {
    Sha1,
    Sha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DigestDescriptor {
    pub algorithm: DigestAlgorithm,
    pub bytes: Vec<u8>,
}

impl DigestDescriptor {
    pub fn new(
        algorithm: DigestAlgorithm,
        bytes: Vec<u8>,
    ) -> Self {
        Self { algorithm, bytes }
    }
}

#[cfg(test)]
mod tests {
    use super::{DigestAlgorithm, DigestDescriptor};

    #[test]
    fn stores_algorithm_and_bytes() {
        let digest_descriptor = DigestDescriptor::new(DigestAlgorithm::Sha256, vec![0x12, 0x34]);

        assert_eq!(digest_descriptor.algorithm, DigestAlgorithm::Sha256);
        assert_eq!(digest_descriptor.bytes, vec![0x12, 0x34]);
    }
}
