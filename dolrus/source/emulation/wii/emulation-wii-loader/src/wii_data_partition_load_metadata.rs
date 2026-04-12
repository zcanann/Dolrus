use emulation_common_disc::{WiiPartitionHeader, WiiPartitionTableEntry};

use crate::WiiPartitionTicket;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiDataPartitionLoadMetadata {
    partition_group_index: usize,
    partition_index_within_group: usize,
    partition_table_entry_offset_bytes: u64,
    partition_offset_bytes: u64,
    partition_ticket: WiiPartitionTicket,
    partition_header: WiiPartitionHeader,
}

impl WiiDataPartitionLoadMetadata {
    pub const fn new(
        partition_group_index: usize,
        partition_index_within_group: usize,
        partition_table_entry_offset_bytes: u64,
        partition_offset_bytes: u64,
        partition_ticket: WiiPartitionTicket,
        partition_header: WiiPartitionHeader,
    ) -> Self {
        Self {
            partition_group_index,
            partition_index_within_group,
            partition_table_entry_offset_bytes,
            partition_offset_bytes,
            partition_ticket,
            partition_header,
        }
    }

    pub const fn from_partition_table_entry_and_header(
        partition_entry: WiiPartitionTableEntry,
        partition_ticket: WiiPartitionTicket,
        partition_header: WiiPartitionHeader,
    ) -> Self {
        Self::new(
            partition_entry.partition_group_index(),
            partition_entry.partition_index_within_group(),
            partition_entry.partition_table_entry_offset_bytes(),
            partition_entry.partition_offset_bytes(),
            partition_ticket,
            partition_header,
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

    pub const fn partition_ticket(self) -> WiiPartitionTicket {
        self.partition_ticket
    }

    pub const fn partition_header(&self) -> &WiiPartitionHeader {
        &self.partition_header
    }

    pub const fn tmd_absolute_offset_bytes(self) -> u64 {
        self.partition_offset_bytes + self.partition_header.tmd_offset_bytes()
    }

    pub const fn cert_chain_absolute_offset_bytes(self) -> u64 {
        self.partition_offset_bytes + self.partition_header.cert_chain_offset_bytes()
    }

    pub const fn h3_table_absolute_offset_bytes(self) -> u64 {
        self.partition_offset_bytes + self.partition_header.h3_table_offset_bytes()
    }

    pub const fn partition_data_absolute_offset_bytes(self) -> u64 {
        self.partition_offset_bytes + self.partition_header.data_offset_bytes()
    }
}

#[cfg(test)]
mod tests {
    use emulation_common_disc::{WiiPartitionHeader, WiiPartitionKind, WiiPartitionTableEntry};

    use crate::WiiPartitionTicket;

    use super::WiiDataPartitionLoadMetadata;

    #[test]
    fn captures_selected_data_partition_coordinates() {
        let partition_entry = WiiPartitionTableEntry::new(0, 1, 0x40028, 0x50000, WiiPartitionKind::Data);
        let partition_ticket = WiiPartitionTicket::new(
            0,
            [
                0x10, 0x32, 0x54, 0x76, 0x98, 0xBA, 0xDC, 0xFE, 0x55, 0x44, 0x33, 0x22, 0x11, 0xAA, 0xBB, 0xCC,
            ],
            0x0123_4567_89AB_CDEF,
            0x89AB_CDEF,
            0x0001_0000_524D_4745,
            3,
            1,
        );
        let partition_header = WiiPartitionHeader::new(0x100, 0x2C0, 0x80, 0x400, 0x1000, 0x20000, 0x40000);

        let metadata = WiiDataPartitionLoadMetadata::from_partition_table_entry_and_header(partition_entry, partition_ticket, partition_header);

        assert_eq!(metadata.partition_group_index(), 0);
        assert_eq!(metadata.partition_index_within_group(), 1);
        assert_eq!(metadata.partition_table_entry_offset_bytes(), 0x40028);
        assert_eq!(metadata.partition_offset_bytes(), 0x50000);
        assert_eq!(metadata.partition_ticket().title_id(), 0x0001_0000_524D_4745);
        assert_eq!(metadata.partition_ticket().common_key_index(), 1);
        assert_eq!(
            metadata
                .partition_ticket()
                .title_key_initialization_vector_bytes(),
            [
                0x00, 0x01, 0x00, 0x00, 0x52, 0x4D, 0x47, 0x45, 0, 0, 0, 0, 0, 0, 0, 0
            ]
        );
        assert_eq!(metadata.partition_header().tmd_size_bytes(), 0x100);
        assert_eq!(metadata.tmd_absolute_offset_bytes(), 0x502C0);
        assert_eq!(metadata.cert_chain_absolute_offset_bytes(), 0x50400);
        assert_eq!(metadata.h3_table_absolute_offset_bytes(), 0x51000);
        assert_eq!(metadata.partition_data_absolute_offset_bytes(), 0x70000);
    }
}
