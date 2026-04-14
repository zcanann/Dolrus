use common_errors::DolrusError;

const WII_BOOTSTRAP_DISC_ID_BYTE_COUNT: usize = 6;
const WII_BOOTSTRAP_RUNNING_GAME_ID_BYTE_COUNT: usize = 4;
const WII_BOOTSTRAP_DISC_ID_ADDRESS: u32 = 0x8000_0000;
const WII_BOOTSTRAP_GAME_ID_POINTER_ADDRESS: u32 = 0x8000_0000;
const WII_BOOTSTRAP_RUNNING_GAME_ID_WORD_ADDRESS: u32 = 0x8000_3180;
const WII_BOOTSTRAP_GAME_ID_POINTER_WORD_ADDRESS: u32 = 0x8000_3184;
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

    pub fn from_low_memory_values(
        disc_id_bytes: [u8; WII_BOOTSTRAP_DISC_ID_BYTE_COUNT],
        running_game_id_bytes: [u8; WII_BOOTSTRAP_RUNNING_GAME_ID_BYTE_COUNT],
        game_id_pointer_address: u32,
        partition_type_word_value: u32,
        partition_word_offset: u32,
    ) -> Result<Self, DolrusError> {
        let handoff = Self::from_disc_id_bytes_and_partition_word_offset(disc_id_bytes, partition_word_offset);

        if game_id_pointer_address != handoff.game_id_pointer_address() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory game id pointer word at 0x{WII_BOOTSTRAP_GAME_ID_POINTER_WORD_ADDRESS:08X} points to 0x{game_id_pointer_address:08X} instead of the disc id at 0x{WII_BOOTSTRAP_DISC_ID_ADDRESS:08X}"
            )));
        }

        let expected_running_game_id_bytes = handoff.running_game_id_bytes();
        if running_game_id_bytes != expected_running_game_id_bytes {
            return Err(DolrusError::new(format!(
                "wii machine low-memory running game id word at 0x{WII_BOOTSTRAP_RUNNING_GAME_ID_WORD_ADDRESS:08X} has 0x{} but the disc id prefix at 0x{WII_BOOTSTRAP_DISC_ID_ADDRESS:08X} is 0x{}",
                format_hex_bytes(&running_game_id_bytes),
                format_hex_bytes(&expected_running_game_id_bytes),
            )));
        }

        if partition_type_word_value != handoff.partition_type_word_value() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory partition type word has 0x{partition_type_word_value:08X} instead of the data partition type 0x{:08X}",
                handoff.partition_type_word_value()
            )));
        }

        Ok(handoff)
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

    pub fn validate_matches_retained_state(
        self,
        retained_handoff: Self,
    ) -> Result<Self, DolrusError> {
        if self.disc_id_bytes() != retained_handoff.disc_id_bytes() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory disc id at 0x{WII_BOOTSTRAP_DISC_ID_ADDRESS:08X} has 0x{} but the retained typed handoff expects 0x{}",
                format_hex_bytes(&self.disc_id_bytes()),
                format_hex_bytes(&retained_handoff.disc_id_bytes()),
            )));
        }
        if self.partition_word_offset() != retained_handoff.partition_word_offset() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory partition offset word has 0x{:08X} but the retained typed handoff expects 0x{:08X}",
                self.partition_word_offset(),
                retained_handoff.partition_word_offset(),
            )));
        }

        Ok(self)
    }

    #[cfg(test)]
    pub const fn partition_offset_bytes(self) -> u64 {
        (self.partition_word_offset as u64) << 2
    }
}

fn format_hex_bytes(bytes: &[u8]) -> String {
    let mut formatted_bytes = String::with_capacity(bytes.len() * 2);
    for byte_value in bytes {
        formatted_bytes.push_str(&format!("{byte_value:02X}"));
    }

    formatted_bytes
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
    fn reconstructs_a_typed_disc_partition_handoff_from_consistent_low_memory_values() {
        let handoff = WiiBootstrapDiscPartitionHandoff::from_low_memory_values(*b"RMGE01", *b"RMGE", 0x8000_0000, 0, 0x0001_4000).unwrap();

        assert_eq!(
            handoff,
            WiiBootstrapDiscPartitionHandoff::from_disc_id_bytes_and_partition_word_offset(*b"RMGE01", 0x0001_4000)
        );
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

    #[test]
    fn rejects_a_running_game_id_that_drifts_away_from_the_disc_id_prefix() {
        let handoff_error = WiiBootstrapDiscPartitionHandoff::from_low_memory_values(*b"RMGE01", *b"RMGJ", 0x8000_0000, 0, 0x0001_4000).unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine low-memory running game id word at 0x80003180 has 0x524D474A but the disc id prefix at 0x80000000 is 0x524D4745"
        );
    }

    #[test]
    fn rejects_a_partition_type_that_drifts_away_from_the_data_partition_kind() {
        let handoff_error = WiiBootstrapDiscPartitionHandoff::from_low_memory_values(*b"RMGE01", *b"RMGE", 0x8000_0000, 1, 0x0001_4000).unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine low-memory partition type word has 0x00000001 instead of the data partition type 0x00000000"
        );
    }

    #[test]
    fn rejects_retained_partition_offset_drift() {
        let handoff_error = WiiBootstrapDiscPartitionHandoff::from_disc_id_bytes_and_partition_word_offset(*b"RMGE01", 0x0001_5000)
            .validate_matches_retained_state(WiiBootstrapDiscPartitionHandoff::from_disc_id_bytes_and_partition_word_offset(
                *b"RMGE01",
                0x0001_4000,
            ))
            .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine low-memory partition offset word has 0x00015000 but the retained typed handoff expects 0x00014000"
        );
    }

    #[test]
    fn rejects_a_game_id_pointer_that_does_not_point_at_the_disc_id() {
        let handoff_error = WiiBootstrapDiscPartitionHandoff::from_low_memory_values(*b"RMGE01", *b"RMGE", 0x8000_0020, 0, 0x0001_4000).unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine low-memory game id pointer word at 0x80003184 points to 0x80000020 instead of the disc id at 0x80000000"
        );
    }
}
