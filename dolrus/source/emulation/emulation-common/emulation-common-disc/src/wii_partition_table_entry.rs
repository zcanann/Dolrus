use crate::WiiPartitionKind;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiPartitionTableEntry {
    partition_group_index: usize,
    partition_index_within_group: usize,
    partition_table_entry_offset_bytes: u64,
    partition_offset_bytes: u64,
    kind: WiiPartitionKind,
}

impl WiiPartitionTableEntry {
    pub const fn new(
        partition_group_index: usize,
        partition_index_within_group: usize,
        partition_table_entry_offset_bytes: u64,
        partition_offset_bytes: u64,
        kind: WiiPartitionKind,
    ) -> Self {
        Self {
            partition_group_index,
            partition_index_within_group,
            partition_table_entry_offset_bytes,
            partition_offset_bytes,
            kind,
        }
    }

    pub const fn partition_group_index(self) -> usize {
        self.partition_group_index
    }

    pub const fn partition_index_within_group(self) -> usize {
        self.partition_index_within_group
    }

    pub const fn partition_table_entry_offset_bytes(self) -> u64 {
        self.partition_table_entry_offset_bytes
    }

    pub const fn partition_offset_bytes(self) -> u64 {
        self.partition_offset_bytes
    }

    pub const fn kind(self) -> WiiPartitionKind {
        self.kind
    }
}

#[cfg(test)]
mod tests {
    use super::WiiPartitionTableEntry;
    use crate::WiiPartitionKind;

    #[test]
    fn stores_partition_entry_metadata() {
        let partition_entry = WiiPartitionTableEntry::new(1, 2, 0x40028, 0x50000, WiiPartitionKind::Data);

        assert_eq!(partition_entry.partition_group_index(), 1);
        assert_eq!(partition_entry.partition_index_within_group(), 2);
        assert_eq!(partition_entry.partition_table_entry_offset_bytes(), 0x40028);
        assert_eq!(partition_entry.partition_offset_bytes(), 0x50000);
        assert_eq!(partition_entry.kind(), WiiPartitionKind::Data);
    }
}
