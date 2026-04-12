use emulation_common_disc::WiiPartitionTableEntry;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiDataPartitionLoadMetadata {
    partition_group_index: usize,
    partition_index_within_group: usize,
    partition_table_entry_offset_bytes: u64,
    partition_offset_bytes: u64,
}

impl WiiDataPartitionLoadMetadata {
    pub const fn new(
        partition_group_index: usize,
        partition_index_within_group: usize,
        partition_table_entry_offset_bytes: u64,
        partition_offset_bytes: u64,
    ) -> Self {
        Self {
            partition_group_index,
            partition_index_within_group,
            partition_table_entry_offset_bytes,
            partition_offset_bytes,
        }
    }

    pub const fn from_partition_table_entry(partition_entry: WiiPartitionTableEntry) -> Self {
        Self::new(
            partition_entry.partition_group_index(),
            partition_entry.partition_index_within_group(),
            partition_entry.partition_table_entry_offset_bytes(),
            partition_entry.partition_offset_bytes(),
        )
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
}

#[cfg(test)]
mod tests {
    use emulation_common_disc::{WiiPartitionKind, WiiPartitionTableEntry};

    use super::WiiDataPartitionLoadMetadata;

    #[test]
    fn captures_selected_data_partition_coordinates() {
        let partition_entry = WiiPartitionTableEntry::new(0, 1, 0x40028, 0x50000, WiiPartitionKind::Data);

        let metadata = WiiDataPartitionLoadMetadata::from_partition_table_entry(partition_entry);

        assert_eq!(metadata.partition_group_index(), 0);
        assert_eq!(metadata.partition_index_within_group(), 1);
        assert_eq!(metadata.partition_table_entry_offset_bytes(), 0x40028);
        assert_eq!(metadata.partition_offset_bytes(), 0x50000);
    }
}
