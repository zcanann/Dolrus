use crate::GbaCartridgeHeader;

const RTC_SIGNATURES: [&[u8]; 1] = [b"SIIRTC_V"];

const RTC_GAME_CODES: [[u8; 4]; 33] = [
    *b"U3IJ", *b"U3IE", *b"U3IP", *b"U32J", *b"U32E", *b"U32P", *b"BLJJ", *b"BLJK", *b"BLVJ", *b"AXVJ", *b"AXVE", *b"AXVP", *b"AXVI", *b"AXVS", *b"AXVD",
    *b"AXVF", *b"AXPJ", *b"AXPE", *b"AXPP", *b"AXPI", *b"AXPS", *b"AXPD", *b"AXPF", *b"BPEJ", *b"BPEE", *b"BPEP", *b"BPEI", *b"BPES", *b"BPED", *b"BPEF",
    *b"BR4J", *b"BKAJ", *b"U33J",
];

pub(crate) fn detect_rtc_hardware(
    rom_bytes: &[u8],
    header: &GbaCartridgeHeader,
) -> bool {
    RTC_SIGNATURES
        .iter()
        .any(|signature_bytes| rom_contains_signature(rom_bytes, signature_bytes))
        || RTC_GAME_CODES.contains(header.game_code())
}

fn rom_contains_signature(
    rom_bytes: &[u8],
    signature_bytes: &[u8],
) -> bool {
    if signature_bytes.is_empty() || rom_bytes.len() < signature_bytes.len() {
        return false;
    }

    rom_bytes
        .windows(signature_bytes.len())
        .any(|window_bytes| window_bytes == signature_bytes)
}
