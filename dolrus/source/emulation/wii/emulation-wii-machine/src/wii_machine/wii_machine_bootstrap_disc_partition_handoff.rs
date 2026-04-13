use common_errors::DolrusError;
use emulation_wii_loader::WiiBootstrapDiscPartitionHandoff;

use super::wii_machine_bootstrap_low_memory::{
    WII_MACHINE_DISC_ID_ADDRESS, WII_MACHINE_GAME_ID_POINTER_WORD_ADDRESS, WII_MACHINE_RUNNING_GAME_ID_WORD_ADDRESS,
};

const WII_MACHINE_DISC_ID_BYTE_COUNT: usize = 6;
const WII_MACHINE_RUNNING_GAME_ID_BYTE_COUNT: usize = 4;

pub(super) fn read_bootstrap_disc_partition_handoff_from_low_memory_values(
    disc_id_bytes: [u8; WII_MACHINE_DISC_ID_BYTE_COUNT],
    running_game_id_bytes: [u8; WII_MACHINE_RUNNING_GAME_ID_BYTE_COUNT],
    game_id_pointer_address: u32,
    partition_type_word_value: u32,
    partition_word_offset: u32,
) -> Result<WiiBootstrapDiscPartitionHandoff, DolrusError> {
    let handoff = WiiBootstrapDiscPartitionHandoff::from_disc_id_bytes_and_partition_word_offset(disc_id_bytes, partition_word_offset);

    if game_id_pointer_address != handoff.game_id_pointer_address() {
        return Err(DolrusError::new(format!(
            "wii machine low-memory game id pointer word at 0x{WII_MACHINE_GAME_ID_POINTER_WORD_ADDRESS:08X} points to 0x{game_id_pointer_address:08X} instead of the disc id at 0x{WII_MACHINE_DISC_ID_ADDRESS:08X}"
        )));
    }

    let expected_running_game_id_bytes = handoff.running_game_id_bytes();
    if running_game_id_bytes != expected_running_game_id_bytes {
        return Err(DolrusError::new(format!(
            "wii machine low-memory running game id word at 0x{WII_MACHINE_RUNNING_GAME_ID_WORD_ADDRESS:08X} has 0x{} but the disc id prefix at 0x{WII_MACHINE_DISC_ID_ADDRESS:08X} is 0x{}",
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

pub(super) fn validate_bootstrap_disc_partition_handoff_matches_retained_state(
    handoff: WiiBootstrapDiscPartitionHandoff,
    retained_handoff: WiiBootstrapDiscPartitionHandoff,
) -> Result<WiiBootstrapDiscPartitionHandoff, DolrusError> {
    if handoff.disc_id_bytes() != retained_handoff.disc_id_bytes() {
        return Err(DolrusError::new(format!(
            "wii machine low-memory disc id at 0x{WII_MACHINE_DISC_ID_ADDRESS:08X} has 0x{} but the retained typed handoff expects 0x{}",
            format_hex_bytes(&handoff.disc_id_bytes()),
            format_hex_bytes(&retained_handoff.disc_id_bytes()),
        )));
    }
    if handoff.partition_word_offset() != retained_handoff.partition_word_offset() {
        return Err(DolrusError::new(format!(
            "wii machine low-memory partition offset word has 0x{:08X} but the retained typed handoff expects 0x{:08X}",
            handoff.partition_word_offset(),
            retained_handoff.partition_word_offset(),
        )));
    }

    Ok(handoff)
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
    use emulation_wii_loader::WiiBootstrapDiscPartitionHandoff;

    use super::{read_bootstrap_disc_partition_handoff_from_low_memory_values, validate_bootstrap_disc_partition_handoff_matches_retained_state};

    #[test]
    fn reconstructs_a_typed_disc_partition_handoff_from_consistent_low_memory_values() {
        let handoff = read_bootstrap_disc_partition_handoff_from_low_memory_values(*b"RMGE01", *b"RMGE", 0x8000_0000, 0, 0x0001_4000).unwrap();

        assert_eq!(
            handoff,
            WiiBootstrapDiscPartitionHandoff::from_disc_id_bytes_and_partition_word_offset(*b"RMGE01", 0x0001_4000)
        );
        assert_eq!(u64::from(handoff.partition_word_offset()) << 2, 0x50000);
    }

    #[test]
    fn rejects_a_running_game_id_that_drifts_away_from_the_disc_id_prefix() {
        let handoff_error = read_bootstrap_disc_partition_handoff_from_low_memory_values(*b"RMGE01", *b"RMGJ", 0x8000_0000, 0, 0x0001_4000).unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine low-memory running game id word at 0x80003180 has 0x524D474A but the disc id prefix at 0x80000000 is 0x524D4745"
        );
    }

    #[test]
    fn rejects_a_partition_type_that_drifts_away_from_the_data_partition_kind() {
        let handoff_error = read_bootstrap_disc_partition_handoff_from_low_memory_values(*b"RMGE01", *b"RMGE", 0x8000_0000, 1, 0x0001_4000).unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine low-memory partition type word has 0x00000001 instead of the data partition type 0x00000000"
        );
    }

    #[test]
    fn rejects_retained_partition_offset_drift() {
        let handoff_error = validate_bootstrap_disc_partition_handoff_matches_retained_state(
            WiiBootstrapDiscPartitionHandoff::from_disc_id_bytes_and_partition_word_offset(*b"RMGE01", 0x0001_5000),
            WiiBootstrapDiscPartitionHandoff::from_disc_id_bytes_and_partition_word_offset(*b"RMGE01", 0x0001_4000),
        )
        .unwrap_err();

        assert_eq!(
            handoff_error.message(),
            "wii machine low-memory partition offset word has 0x00015000 but the retained typed handoff expects 0x00014000"
        );
    }
}
