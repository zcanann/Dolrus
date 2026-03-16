use crate::GbaCartridgeHeader;

const RTC_SIGNATURES: [&[u8]; 1] = [b"SIIRTC_V"];

const RTC_GAME_CODES: [[u8; 4]; 33] = [
    *b"U3IJ", *b"U3IE", *b"U3IP", *b"U32J", *b"U32E", *b"U32P", *b"BLJJ", *b"BLJK", *b"BLVJ", *b"AXVJ", *b"AXVE", *b"AXVP", *b"AXVI", *b"AXVS", *b"AXVD",
    *b"AXVF", *b"AXPJ", *b"AXPE", *b"AXPP", *b"AXPI", *b"AXPS", *b"AXPD", *b"AXPF", *b"BPEJ", *b"BPEE", *b"BPEP", *b"BPEI", *b"BPES", *b"BPED", *b"BPEF",
    *b"BR4J", *b"BKAJ", *b"U33J",
];

const LIGHT_SENSOR_GAME_CODES: [[u8; 4]; 7] = [
    *b"U3IJ", *b"U3IE", *b"U3IP", *b"U32J", *b"U32E", *b"U32P", *b"U33J",
];

const GYRO_GAME_CODES: [[u8; 4]; 3] = [*b"RZWJ", *b"RZWE", *b"RZWP"];
const TILT_GAME_CODES: [[u8; 4]; 4] = [*b"KHPJ", *b"KYGJ", *b"KYGE", *b"KYGP"];

const RUMBLE_ONLY_GAME_CODES: [[u8; 4]; 4] = [*b"V49J", *b"V49E", *b"V49P", *b"2GBP"];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaCartridgeHardwareProfile {
    gyro_enabled: bool,
    light_sensor_enabled: bool,
    rtc_enabled: bool,
    rumble_enabled: bool,
    tilt_enabled: bool,
}

impl GbaCartridgeHardwareProfile {
    pub(crate) fn detect(
        rom_bytes: &[u8],
        header: &GbaCartridgeHeader,
    ) -> Self {
        let game_code = header.game_code();
        let gyro_enabled = GYRO_GAME_CODES.contains(game_code);
        Self {
            gyro_enabled,
            light_sensor_enabled: LIGHT_SENSOR_GAME_CODES.contains(game_code),
            rumble_enabled: RUMBLE_ONLY_GAME_CODES.contains(game_code) || gyro_enabled,
            rtc_enabled: RTC_SIGNATURES
                .iter()
                .any(|signature_bytes| rom_contains_signature(rom_bytes, signature_bytes))
                || RTC_GAME_CODES.contains(game_code),
            tilt_enabled: TILT_GAME_CODES.contains(game_code),
        }
    }

    pub(crate) const fn gyro_enabled(self) -> bool {
        self.gyro_enabled
    }

    pub(crate) const fn light_sensor_enabled(self) -> bool {
        self.light_sensor_enabled
    }

    pub(crate) const fn rtc_enabled(self) -> bool {
        self.rtc_enabled
    }

    pub(crate) const fn rumble_enabled(self) -> bool {
        self.rumble_enabled
    }

    pub(crate) const fn tilt_enabled(self) -> bool {
        self.tilt_enabled
    }

    pub(crate) const fn has_gpio(self) -> bool {
        self.gyro_enabled || self.light_sensor_enabled || self.rtc_enabled || self.rumble_enabled
    }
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
