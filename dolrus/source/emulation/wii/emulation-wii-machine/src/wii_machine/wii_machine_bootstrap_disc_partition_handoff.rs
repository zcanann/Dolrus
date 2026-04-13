use common_errors::DolrusError;

use super::wii_machine_bootstrap_low_memory::{
    WII_MACHINE_DISC_ID_ADDRESS, WII_MACHINE_GAME_ID_POINTER_WORD_ADDRESS, WII_MACHINE_RUNNING_GAME_ID_WORD_ADDRESS,
};

const WII_MACHINE_DISC_ID_BYTE_COUNT: usize = 6;
const WII_MACHINE_RUNNING_GAME_ID_BYTE_COUNT: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiMachineBootstrapDiscPartitionHandoff {
    disc_id_bytes: [u8; WII_MACHINE_DISC_ID_BYTE_COUNT],
    running_game_id_bytes: [u8; WII_MACHINE_RUNNING_GAME_ID_BYTE_COUNT],
    game_id_pointer_address: u32,
    partition_type_word_value: u32,
    partition_word_offset: u32,
}

impl WiiMachineBootstrapDiscPartitionHandoff {
    pub(crate) const fn new(
        disc_id_bytes: [u8; WII_MACHINE_DISC_ID_BYTE_COUNT],
        running_game_id_bytes: [u8; WII_MACHINE_RUNNING_GAME_ID_BYTE_COUNT],
        game_id_pointer_address: u32,
        partition_type_word_value: u32,
        partition_word_offset: u32,
    ) -> Self {
        Self {
            disc_id_bytes,
            running_game_id_bytes,
            game_id_pointer_address,
            partition_type_word_value,
            partition_word_offset,
        }
    }

    pub(crate) fn from_low_memory_values(
        disc_id_bytes: [u8; WII_MACHINE_DISC_ID_BYTE_COUNT],
        running_game_id_bytes: [u8; WII_MACHINE_RUNNING_GAME_ID_BYTE_COUNT],
        game_id_pointer_address: u32,
        partition_type_word_value: u32,
        partition_word_offset: u32,
    ) -> Result<Self, DolrusError> {
        if game_id_pointer_address != WII_MACHINE_DISC_ID_ADDRESS {
            return Err(DolrusError::new(format!(
                "wii machine low-memory game id pointer word at 0x{WII_MACHINE_GAME_ID_POINTER_WORD_ADDRESS:08X} points to 0x{game_id_pointer_address:08X} instead of the disc id at 0x{WII_MACHINE_DISC_ID_ADDRESS:08X}"
            )));
        }

        let expected_running_game_id_bytes = [
            disc_id_bytes[0],
            disc_id_bytes[1],
            disc_id_bytes[2],
            disc_id_bytes[3],
        ];
        if running_game_id_bytes != expected_running_game_id_bytes {
            return Err(DolrusError::new(format!(
                "wii machine low-memory running game id word at 0x{WII_MACHINE_RUNNING_GAME_ID_WORD_ADDRESS:08X} has 0x{} but the disc id prefix at 0x{WII_MACHINE_DISC_ID_ADDRESS:08X} is 0x{}",
                format_hex_bytes(&running_game_id_bytes),
                format_hex_bytes(&expected_running_game_id_bytes),
            )));
        }

        Ok(Self::new(
            disc_id_bytes,
            running_game_id_bytes,
            game_id_pointer_address,
            partition_type_word_value,
            partition_word_offset,
        ))
    }

    pub const fn disc_id_bytes(self) -> [u8; WII_MACHINE_DISC_ID_BYTE_COUNT] {
        self.disc_id_bytes
    }

    pub const fn running_game_id_bytes(self) -> [u8; WII_MACHINE_RUNNING_GAME_ID_BYTE_COUNT] {
        self.running_game_id_bytes
    }

    pub const fn game_id_pointer_address(self) -> u32 {
        self.game_id_pointer_address
    }

    pub const fn partition_type_word_value(self) -> u32 {
        self.partition_type_word_value
    }

    pub const fn partition_word_offset(self) -> u32 {
        self.partition_word_offset
    }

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
    use super::WiiMachineBootstrapDiscPartitionHandoff;

    #[test]
    fn reconstructs_a_typed_disc_partition_handoff_from_consistent_low_memory_values() {
        let handoff = WiiMachineBootstrapDiscPartitionHandoff::from_low_memory_values(*b"RMGE01", *b"RMGE", 0x8000_0000, 0, 0x0001_4000).unwrap();

        assert_eq!(
            handoff,
            WiiMachineBootstrapDiscPartitionHandoff::new(*b"RMGE01", *b"RMGE", 0x8000_0000, 0, 0x0001_4000)
        );
        assert_eq!(handoff.partition_offset_bytes(), 0x50000);
    }

    #[test]
    fn rejects_a_running_game_id_that_drifts_away_from_the_disc_id_prefix() {
        let handoff_error = WiiMachineBootstrapDiscPartitionHandoff::from_low_memory_values(*b"RMGE01", *b"RMGJ", 0x8000_0000, 0, 0x0001_4000).unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine low-memory running game id word at 0x80003180 has 0x524D474A but the disc id prefix at 0x80000000 is 0x524D4745"
        );
    }
}
