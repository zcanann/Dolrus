const WII_PARTITION_COMMON_KEY_BYTE_COUNT: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiPartitionCommonKey {
    index: u8,
    key_bytes: [u8; WII_PARTITION_COMMON_KEY_BYTE_COUNT],
}

impl WiiPartitionCommonKey {
    pub const fn new(
        index: u8,
        key_bytes: [u8; WII_PARTITION_COMMON_KEY_BYTE_COUNT],
    ) -> Self {
        Self { index, key_bytes }
    }

    pub const fn index(self) -> u8 {
        self.index
    }

    pub const fn key_bytes(self) -> [u8; WII_PARTITION_COMMON_KEY_BYTE_COUNT] {
        self.key_bytes
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WiiPartitionDecryptionKeys {
    common_keys: Vec<WiiPartitionCommonKey>,
}

impl WiiPartitionDecryptionKeys {
    pub fn new() -> Self {
        Self { common_keys: Vec::new() }
    }

    pub fn with_common_key(
        mut self,
        index: u8,
        key_bytes: [u8; WII_PARTITION_COMMON_KEY_BYTE_COUNT],
    ) -> Self {
        let common_key = WiiPartitionCommonKey::new(index, key_bytes);
        match self
            .common_keys
            .iter_mut()
            .find(|existing_common_key| existing_common_key.index() == index)
        {
            Some(existing_common_key) => *existing_common_key = common_key,
            None => self.common_keys.push(common_key),
        }
        self
    }

    pub fn common_key_bytes_for_index(
        &self,
        index: u8,
    ) -> Option<[u8; WII_PARTITION_COMMON_KEY_BYTE_COUNT]> {
        self.common_keys
            .iter()
            .find(|common_key| common_key.index() == index)
            .map(|common_key| common_key.key_bytes())
    }

    pub fn common_keys(&self) -> &[WiiPartitionCommonKey] {
        &self.common_keys
    }
}

#[cfg(test)]
mod tests {
    use super::{WiiPartitionCommonKey, WiiPartitionDecryptionKeys};

    #[test]
    fn stores_and_replaces_common_keys_by_index() {
        let decryption_keys = WiiPartitionDecryptionKeys::new()
            .with_common_key(0, [0x11; 16])
            .with_common_key(1, [0x22; 16])
            .with_common_key(0, [0x33; 16]);

        assert_eq!(decryption_keys.common_keys().len(), 2);
        assert_eq!(decryption_keys.common_key_bytes_for_index(0), Some([0x33; 16]));
        assert_eq!(decryption_keys.common_key_bytes_for_index(1), Some([0x22; 16]));
        assert_eq!(decryption_keys.common_key_bytes_for_index(2), None);
    }

    #[test]
    fn exposes_common_key_fields() {
        let common_key = WiiPartitionCommonKey::new(7, [0x5A; 16]);

        assert_eq!(common_key.index(), 7);
        assert_eq!(common_key.key_bytes(), [0x5A; 16]);
    }
}
