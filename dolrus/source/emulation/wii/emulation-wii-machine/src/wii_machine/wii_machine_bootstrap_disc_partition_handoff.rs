use common_errors::DolrusError;
use emulation_wii_loader::{WiiBootstrapDiscPartitionHandoff, WiiProgramLoadReport};

use super::wii_machine_bootstrap_low_memory::{
    WII_MACHINE_DISC_ID_ADDRESS, WII_MACHINE_GAME_ID_POINTER_WORD_ADDRESS, WII_MACHINE_RUNNING_GAME_ID_WORD_ADDRESS,
};

const WII_MACHINE_DISC_ID_BYTE_COUNT: usize = 6;
const WII_MACHINE_RUNNING_GAME_ID_BYTE_COUNT: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WiiMachineBootstrapDiscPartitionHandoff {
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

    pub(crate) fn from_program_load_report(load_report: &WiiProgramLoadReport) -> Result<Self, DolrusError> {
        let shared_handoff = load_report.bootstrap_disc_partition_handoff()?;

        Ok(Self::from_shared_handoff(shared_handoff))
    }

    pub(crate) fn from_low_memory_values(
        disc_id_bytes: [u8; WII_MACHINE_DISC_ID_BYTE_COUNT],
        running_game_id_bytes: [u8; WII_MACHINE_RUNNING_GAME_ID_BYTE_COUNT],
        game_id_pointer_address: u32,
        partition_type_word_value: u32,
        partition_word_offset: u32,
    ) -> Result<Self, DolrusError> {
        let expected_handoff = WiiBootstrapDiscPartitionHandoff::from_disc_id_bytes_and_partition_word_offset(disc_id_bytes, partition_word_offset);

        if game_id_pointer_address != expected_handoff.game_id_pointer_address() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory game id pointer word at 0x{WII_MACHINE_GAME_ID_POINTER_WORD_ADDRESS:08X} points to 0x{game_id_pointer_address:08X} instead of the disc id at 0x{WII_MACHINE_DISC_ID_ADDRESS:08X}"
            )));
        }

        let expected_running_game_id_bytes = expected_handoff.running_game_id_bytes();
        if running_game_id_bytes != expected_running_game_id_bytes {
            return Err(DolrusError::new(format!(
                "wii machine low-memory running game id word at 0x{WII_MACHINE_RUNNING_GAME_ID_WORD_ADDRESS:08X} has 0x{} but the disc id prefix at 0x{WII_MACHINE_DISC_ID_ADDRESS:08X} is 0x{}",
                format_hex_bytes(&running_game_id_bytes),
                format_hex_bytes(&expected_running_game_id_bytes),
            )));
        }

        if partition_type_word_value != expected_handoff.partition_type_word_value() {
            return Err(DolrusError::new(format!(
                "wii machine low-memory partition type word has 0x{partition_type_word_value:08X} instead of the data partition type 0x{:08X}",
                expected_handoff.partition_type_word_value()
            )));
        }

        Ok(Self::from_shared_handoff(expected_handoff))
    }

    pub(crate) fn validate_matches_retained_bootstrap_state(
        self,
        retained_handoff: Self,
    ) -> Result<Self, DolrusError> {
        if self.disc_id_bytes != retained_handoff.disc_id_bytes {
            return Err(DolrusError::new(format!(
                "wii machine low-memory disc id at 0x{WII_MACHINE_DISC_ID_ADDRESS:08X} has 0x{} but the retained typed handoff expects 0x{}",
                format_hex_bytes(&self.disc_id_bytes),
                format_hex_bytes(&retained_handoff.disc_id_bytes),
            )));
        }
        if self.partition_word_offset != retained_handoff.partition_word_offset {
            return Err(DolrusError::new(format!(
                "wii machine low-memory partition offset word has 0x{:08X} but the retained typed handoff expects 0x{:08X}",
                self.partition_word_offset, retained_handoff.partition_word_offset
            )));
        }

        Ok(self)
    }

    const fn from_shared_handoff(shared_handoff: WiiBootstrapDiscPartitionHandoff) -> Self {
        Self::new(
            shared_handoff.disc_id_bytes(),
            shared_handoff.running_game_id_bytes(),
            shared_handoff.game_id_pointer_address(),
            shared_handoff.partition_type_word_value(),
            shared_handoff.partition_word_offset(),
        )
    }

    #[cfg(test)]
    pub(crate) const fn partition_offset_bytes(self) -> u64 {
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

    #[test]
    fn rejects_a_partition_type_that_drifts_away_from_the_data_partition_kind() {
        let handoff_error = WiiMachineBootstrapDiscPartitionHandoff::from_low_memory_values(*b"RMGE01", *b"RMGE", 0x8000_0000, 1, 0x0001_4000).unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine low-memory partition type word has 0x00000001 instead of the data partition type 0x00000000"
        );
    }
}
