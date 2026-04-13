use common_errors::DolrusError;

const WII_BOOTSTRAP_DISC_ID_BYTE_COUNT: usize = 6;
const WII_BOOTSTRAP_RUNNING_GAME_ID_BYTE_COUNT: usize = 4;
const WII_BOOTSTRAP_GAME_ID_POINTER_ADDRESS: u32 = 0x8000_0000;
const WII_BOOTSTRAP_DATA_PARTITION_TYPE_WORD_VALUE: u32 = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiBootstrapDiscPartitionHandoff {
    disc_id_bytes: [u8; WII_BOOTSTRAP_DISC_ID_BYTE_COUNT],
    partition_word_offset: u32,
}

impl WiiBootstrapDiscPartitionHandoff {
    pub const fn from_disc_id_bytes_and_partition_word_offset(
        disc_id_bytes: [u8; WII_BOOTSTRAP_DISC_ID_BYTE_COUNT],
        partition_word_offset: u32,
    ) -> Self {
        Self {
            disc_id_bytes,
            partition_word_offset,
        }
    }

    pub fn from_disc_id_bytes_and_partition_offset_bytes(
        disc_id_bytes: [u8; WII_BOOTSTRAP_DISC_ID_BYTE_COUNT],
        partition_offset_bytes: u64,
    ) -> Result<Self, DolrusError> {
        if partition_offset_bytes & 0x3 != 0 {
            return Err(DolrusError::new(format!(
                "wii bootstrap disc partition handoff requires a 4-byte aligned partition offset but received 0x{partition_offset_bytes:016X}"
            )));
        }

        let partition_word_offset = u32::try_from(partition_offset_bytes >> 2).map_err(|_| {
            DolrusError::new(format!(
                "wii bootstrap disc partition handoff could not represent partition word offset 0x{:016X} as u32",
                partition_offset_bytes >> 2
            ))
        })?;

        Ok(Self::from_disc_id_bytes_and_partition_word_offset(disc_id_bytes, partition_word_offset))
    }

    pub const fn disc_id_bytes(self) -> [u8; WII_BOOTSTRAP_DISC_ID_BYTE_COUNT] {
        self.disc_id_bytes
    }

    pub const fn running_game_id_bytes(self) -> [u8; WII_BOOTSTRAP_RUNNING_GAME_ID_BYTE_COUNT] {
        [
            self.disc_id_bytes[0],
            self.disc_id_bytes[1],
            self.disc_id_bytes[2],
            self.disc_id_bytes[3],
        ]
    }

    pub const fn game_id_pointer_address(self) -> u32 {
        WII_BOOTSTRAP_GAME_ID_POINTER_ADDRESS
    }

    pub const fn partition_type_word_value(self) -> u32 {
        WII_BOOTSTRAP_DATA_PARTITION_TYPE_WORD_VALUE
    }

    pub const fn partition_word_offset(self) -> u32 {
        self.partition_word_offset
    }

    #[cfg(test)]
    pub const fn partition_offset_bytes(self) -> u64 {
        (self.partition_word_offset as u64) << 2
    }
}

#[cfg(test)]
mod tests {
    use super::WiiBootstrapDiscPartitionHandoff;

    #[test]
    fn derives_the_low_memory_disc_partition_handoff_words_from_disc_bytes_and_partition_offset() {
        let handoff = WiiBootstrapDiscPartitionHandoff::from_disc_id_bytes_and_partition_offset_bytes(*b"RMGE01", 0x50000).unwrap();

        assert_eq!(handoff.disc_id_bytes(), *b"RMGE01");
        assert_eq!(handoff.running_game_id_bytes(), *b"RMGE");
        assert_eq!(handoff.game_id_pointer_address(), 0x8000_0000);
        assert_eq!(handoff.partition_type_word_value(), 0);
        assert_eq!(handoff.partition_word_offset(), 0x0001_4000);
        assert_eq!(handoff.partition_offset_bytes(), 0x50000);
    }

    #[test]
    fn rejects_unaligned_partition_offsets() {
        let handoff_error = WiiBootstrapDiscPartitionHandoff::from_disc_id_bytes_and_partition_offset_bytes(*b"RMGE01", 0x50002).unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii bootstrap disc partition handoff requires a 4-byte aligned partition offset but received 0x0000000000050002"
        );
    }
}
