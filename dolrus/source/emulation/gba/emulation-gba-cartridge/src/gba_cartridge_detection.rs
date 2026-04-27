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

    for byte_index in 0..rom_bytes.len() {
        let remaining_rom_bytes = &rom_bytes[byte_index..];

        if !rtc_gpio && slice_starts_with_any(remaining_rom_bytes, &RTC_SIGNATURES) {
            rtc_gpio = true;
        }

        for (signature_index, (signature_bytes, _)) in SAVE_SIGNATURES.iter().enumerate() {
            if !save_signature_hits[signature_index] && remaining_rom_bytes.starts_with(signature_bytes) {
                save_signature_hits[signature_index] = true;
                save_signature_hit_count += 1;
            }
        }

        if rtc_gpio && save_signature_hit_count == SAVE_SIGNATURES.len() {
            break;
        }
    }

    let save_type = SAVE_SIGNATURES
        .iter()
        .enumerate()
        .find_map(|(signature_index, (_, save_type))| save_signature_hits[signature_index].then_some(*save_type));

    GbaCartridgeRomDetection { rtc_gpio, save_type }
}

fn slice_starts_with_any<const SIGNATURE_COUNT: usize>(
    rom_bytes: &[u8],
    signature_bytes: &[&[u8]; SIGNATURE_COUNT],
) -> bool {
    signature_bytes
        .iter()
        .any(|signature_bytes| !signature_bytes.is_empty() && rom_bytes.starts_with(signature_bytes))
}
