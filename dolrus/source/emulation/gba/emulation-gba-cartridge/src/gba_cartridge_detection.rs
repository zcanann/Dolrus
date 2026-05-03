use crate::GbaCartridgeSaveType;

const RTC_SIGNATURES: [&[u8]; 1] = [b"SIIRTC_V"];

const SAVE_SIGNATURES: [(&[u8], GbaCartridgeSaveType); 5] = [
    (b"FLASH1M_V", GbaCartridgeSaveType::Flash1M),
    (b"FLASH512_V", GbaCartridgeSaveType::Flash512),
    (b"FLASH_V", GbaCartridgeSaveType::Flash512),
    (b"EEPROM_V", GbaCartridgeSaveType::Eeprom),
    (b"SRAM_V", GbaCartridgeSaveType::Sram),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeRomDetection {
    rtc_gpio: bool,
    save_type: Option<GbaCartridgeSaveType>,
}

impl GbaCartridgeRomDetection {
    pub(crate) const fn rtc_gpio(self) -> bool {
        self.rtc_gpio
    }

    pub(crate) const fn save_type(self) -> Option<GbaCartridgeSaveType> {
        self.save_type
    }
}

pub(crate) fn detect_rom_features(rom_bytes: &[u8]) -> GbaCartridgeRomDetection {
    let mut rtc_gpio = false;
    let mut save_signature_hits = [false; SAVE_SIGNATURES.len()];
    let mut save_signature_hit_count = 0;

    for (byte_index, first_byte) in rom_bytes.iter().copied().enumerate() {
        let remaining_rom_bytes = &rom_bytes[byte_index..];

        match first_byte {
            b'S' => {
                if !rtc_gpio && slice_starts_with_any(remaining_rom_bytes, &RTC_SIGNATURES) {
                    rtc_gpio = true;
                }
                if record_save_signature_hit(remaining_rom_bytes, &mut save_signature_hits, 4) {
                    save_signature_hit_count += 1;
                }
            }
            b'F' => {
                for signature_index in 0..3 {
                    if record_save_signature_hit(remaining_rom_bytes, &mut save_signature_hits, signature_index) {
                        save_signature_hit_count += 1;
                    }
                }
            }
            b'E' => {
                if record_save_signature_hit(remaining_rom_bytes, &mut save_signature_hits, 3) {
                    save_signature_hit_count += 1;
                }
            }
            _ => {}
        }

        if rtc_gpio && (save_signature_hits[0] || save_signature_hit_count == SAVE_SIGNATURES.len()) {
            break;
        }
    }

    let save_type = SAVE_SIGNATURES
        .iter()
        .enumerate()
        .find_map(|(signature_index, (_, save_type))| save_signature_hits[signature_index].then_some(*save_type));

    GbaCartridgeRomDetection { rtc_gpio, save_type }
}

fn record_save_signature_hit(
    rom_bytes: &[u8],
    save_signature_hits: &mut [bool; SAVE_SIGNATURES.len()],
    signature_index: usize,
) -> bool {
    if save_signature_hits[signature_index] {
        return false;
    }

    let (signature_bytes, _) = SAVE_SIGNATURES[signature_index];
    if !rom_bytes.starts_with(signature_bytes) {
        return false;
    }

    save_signature_hits[signature_index] = true;
    true
}

fn slice_starts_with_any<const SIGNATURE_COUNT: usize>(
    rom_bytes: &[u8],
    signature_bytes: &[&[u8]; SIGNATURE_COUNT],
) -> bool {
    signature_bytes
        .iter()
        .any(|signature_bytes| !signature_bytes.is_empty() && rom_bytes.starts_with(signature_bytes))
}
