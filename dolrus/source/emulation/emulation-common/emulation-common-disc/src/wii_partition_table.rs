use std::convert::TryFrom;

use common_errors::DolrusError;

use crate::{WiiPartitionKind, WiiPartitionTableEntry};

const WII_PARTITION_GROUP_COUNT: usize = 4;
const WII_PARTITION_GROUP_DESCRIPTOR_BYTE_COUNT: usize = 8;
const WII_PARTITION_TABLE_ENTRY_BYTE_COUNT: usize = 8;
const WII_PARTITION_GROUP_DIRECTORY_OFFSET: usize = 0x40000;

pub const WII_PARTITION_GROUP_DIRECTORY_REQUIRED_BYTE_COUNT: usize =
    WII_PARTITION_GROUP_DIRECTORY_OFFSET + (WII_PARTITION_GROUP_COUNT * WII_PARTITION_GROUP_DESCRIPTOR_BYTE_COUNT);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WiiPartitionTable {
    entries: Vec<WiiPartitionTableEntry>,
}

impl WiiPartitionTable {
    /// Parses the Wii partition group directory and every reachable partition-table entry.
    pub fn parse(disc_bytes: &[u8]) -> Result<Self, DolrusError> {
        if disc_bytes.len() < WII_PARTITION_GROUP_DIRECTORY_REQUIRED_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "wii partition table requires at least {WII_PARTITION_GROUP_DIRECTORY_REQUIRED_BYTE_COUNT} bytes but received {}",
                disc_bytes.len()
            )));
        }

        let mut entries = Vec::new();
        for partition_group_index in 0..WII_PARTITION_GROUP_COUNT {
            let group_descriptor_offset = WII_PARTITION_GROUP_DIRECTORY_OFFSET + (partition_group_index * WII_PARTITION_GROUP_DESCRIPTOR_BYTE_COUNT);
            let partition_count = usize::try_from(read_big_endian_u32(disc_bytes, group_descriptor_offset)?)
                .map_err(|_| DolrusError::new(format!("wii partition group {partition_group_index} partition count overflowed")))?;

            if partition_count == 0 {
                continue;
            }

            let partition_table_offset_words = read_big_endian_u32(disc_bytes, group_descriptor_offset + 4)?;
            let partition_table_offset_bytes = u64::from(partition_table_offset_words) << 2;
            let partition_table_offset = usize::try_from(partition_table_offset_bytes).map_err(|_| {
                DolrusError::new(format!(
                    "wii partition group {partition_group_index} table offset {partition_table_offset_bytes} does not fit in host usize"
                ))
            })?;
            let partition_table_byte_count = partition_count
                .checked_mul(WII_PARTITION_TABLE_ENTRY_BYTE_COUNT)
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "wii partition group {partition_group_index} entry byte count overflowed for {partition_count} entries"
                    ))
                })?;
            let partition_table_required_byte_count = partition_table_offset
                .checked_add(partition_table_byte_count)
                .ok_or_else(|| DolrusError::new(format!("wii partition group {partition_group_index} required byte count overflowed")))?;

            if disc_bytes.len() < partition_table_required_byte_count {
                return Err(DolrusError::new(format!(
                    "wii partition group {partition_group_index} table requires at least {partition_table_required_byte_count} bytes but received {}",
                    disc_bytes.len()
                )));
            }

            for partition_index_within_group in 0..partition_count {
                let partition_table_entry_offset = partition_table_offset + (partition_index_within_group * WII_PARTITION_TABLE_ENTRY_BYTE_COUNT);
                let partition_offset_words = read_big_endian_u32(disc_bytes, partition_table_entry_offset)?;
                let partition_kind_type_code = read_big_endian_u32(disc_bytes, partition_table_entry_offset + 4)?;

                entries.push(WiiPartitionTableEntry::new(
                    partition_group_index,
                    partition_index_within_group,
                    partition_table_entry_offset as u64,
                    u64::from(partition_offset_words) << 2,
                    WiiPartitionKind::from_type_code(partition_kind_type_code),
                ));
            }
        }

        Ok(Self { entries })
    }

    pub fn entries(&self) -> &[WiiPartitionTableEntry] {
        &self.entries
    }

    pub fn first_partition_of_kind(
        &self,
        kind: WiiPartitionKind,
    ) -> Option<WiiPartitionTableEntry> {
        self.entries
            .iter()
            .copied()
            .find(|partition_entry| partition_entry.kind() == kind)
    }
}

fn read_big_endian_u32(
    disc_bytes: &[u8],
    byte_offset: usize,
) -> Result<u32, DolrusError> {
    let required_byte_count = byte_offset
        .checked_add(4)
        .ok_or_else(|| DolrusError::new("wii partition table byte offset overflowed"))?;
    if disc_bytes.len() < required_byte_count {
        return Err(DolrusError::new(format!(
            "wii partition table requires at least {required_byte_count} bytes but received {}",
            disc_bytes.len()
        )));
    }

    Ok(u32::from_be_bytes([
        disc_bytes[byte_offset],
        disc_bytes[byte_offset + 1],
        disc_bytes[byte_offset + 2],
        disc_bytes[byte_offset + 3],
    ]))
}

#[cfg(test)]
mod tests {
    use super::{WII_PARTITION_GROUP_DIRECTORY_REQUIRED_BYTE_COUNT, WiiPartitionTable};
    use crate::WiiPartitionKind;

    #[test]
    fn parses_partition_groups_and_entries() {
        let mut disc_bytes = vec![0u8; 0x40038];
        write_big_endian_u32(&mut disc_bytes, 0x40000, 2);
        write_big_endian_u32(&mut disc_bytes, 0x40004, 0x40020 >> 2);
        write_big_endian_u32(&mut disc_bytes, 0x40008, 1);
        write_big_endian_u32(&mut disc_bytes, 0x4000C, 0x40030 >> 2);

        write_big_endian_u32(&mut disc_bytes, 0x40020, 0x50000 >> 2);
        write_big_endian_u32(&mut disc_bytes, 0x40024, 0);
        write_big_endian_u32(&mut disc_bytes, 0x40028, 0x60000 >> 2);
        write_big_endian_u32(&mut disc_bytes, 0x4002C, 1);
        write_big_endian_u32(&mut disc_bytes, 0x40030, 0x70000 >> 2);
        write_big_endian_u32(&mut disc_bytes, 0x40034, 2);

        let partition_table = WiiPartitionTable::parse(&disc_bytes).unwrap();

        assert_eq!(partition_table.entries().len(), 3);

        let data_partition = partition_table
            .first_partition_of_kind(WiiPartitionKind::Data)
            .unwrap();
        assert_eq!(data_partition.partition_group_index(), 0);
        assert_eq!(data_partition.partition_index_within_group(), 0);
        assert_eq!(data_partition.partition_table_entry_offset_bytes(), 0x40020);
        assert_eq!(data_partition.partition_offset_bytes(), 0x50000);

        let channel_partition = partition_table
            .first_partition_of_kind(WiiPartitionKind::ChannelInstaller)
            .unwrap();
        assert_eq!(channel_partition.partition_group_index(), 1);
        assert_eq!(channel_partition.partition_index_within_group(), 0);
    }

    #[test]
    fn rejects_truncated_partition_group_directory() {
        let parse_error = WiiPartitionTable::parse(&vec![0u8; WII_PARTITION_GROUP_DIRECTORY_REQUIRED_BYTE_COUNT - 1]).unwrap_err();

        assert_eq!(parse_error.message(), "wii partition table requires at least 262176 bytes but received 262175");
    }

    #[test]
    fn rejects_partition_groups_whose_tables_extend_past_the_disc_bytes() {
        let mut disc_bytes = vec![0u8; WII_PARTITION_GROUP_DIRECTORY_REQUIRED_BYTE_COUNT];
        write_big_endian_u32(&mut disc_bytes, 0x40000, 1);
        write_big_endian_u32(&mut disc_bytes, 0x40004, 0x40020 >> 2);

        let parse_error = WiiPartitionTable::parse(&disc_bytes).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "wii partition group 0 table requires at least 262184 bytes but received 262176"
        );
    }

    fn write_big_endian_u32(
        disc_bytes: &mut [u8],
        byte_offset: usize,
        value: u32,
    ) {
        disc_bytes[byte_offset..byte_offset + 4].copy_from_slice(&value.to_be_bytes());
    }
}
