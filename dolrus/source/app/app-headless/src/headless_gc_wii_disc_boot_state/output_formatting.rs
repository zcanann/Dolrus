use emulation_common_disc::DiscFormat;
use emulation_wii_loader::WiiPartitionDecryptionKeys;

pub(super) fn format_common_key_indexes(wii_partition_decryption_keys: &WiiPartitionDecryptionKeys) -> String {
    if wii_partition_decryption_keys.common_keys().is_empty() {
        return String::from("none");
    }

    wii_partition_decryption_keys
        .common_keys()
        .iter()
        .map(|common_key| common_key.index().to_string())
        .collect::<Vec<_>>()
        .join(",")
}

pub(super) fn format_disc_format(disc_format: DiscFormat) -> &'static str {
    match disc_format {
        DiscFormat::GameCubeOpticalDisc => "GameCubeOpticalDisc",
        DiscFormat::WiiOpticalDisc => "WiiOpticalDisc",
    }
}

pub(super) fn format_hex_u32(value: u32) -> String {
    format!("0x{value:08X}")
}

pub(super) fn format_hex_u64(value: u64) -> String {
    format!("0x{value:08X}")
}

pub(super) fn format_yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}
