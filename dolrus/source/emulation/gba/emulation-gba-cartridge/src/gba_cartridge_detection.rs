use crate::gba_cartridge_hardware_profile::GbaCartridgeHardwareProfile;
use crate::{GbaCartridgeHeader, GbaCartridgeSaveType};

const RTC_SIGNATURES: [&[u8]; 1] = [b"SIIRTC_V"];

const SAVE_SIGNATURES: [(&[u8], GbaCartridgeSaveType); 5] = [
    (b"FLASH1M_V", GbaCartridgeSaveType::Flash1M),
    (b"FLASH512_V", GbaCartridgeSaveType::Flash512),
    (b"FLASH_V", GbaCartridgeSaveType::Flash512),
    (b"EEPROM_V", GbaCartridgeSaveType::Eeprom),
    (b"SRAM_V", GbaCartridgeSaveType::Sram),
];

const EEPROM_RTC_LIGHT_HARDWARE_PROFILE: GbaCartridgeHardwareProfile = GbaCartridgeHardwareProfile::new(false, true, true, false, false);
const FLASH_RTC_HARDWARE_PROFILE: GbaCartridgeHardwareProfile = GbaCartridgeHardwareProfile::new(false, false, true, false, false);
const SRAM_RUMBLE_HARDWARE_PROFILE: GbaCartridgeHardwareProfile = GbaCartridgeHardwareProfile::new(false, false, false, true, false);
const SRAM_RUMBLE_GYRO_HARDWARE_PROFILE: GbaCartridgeHardwareProfile = GbaCartridgeHardwareProfile::new(true, false, false, true, false);
const EEPROM_TILT_HARDWARE_PROFILE: GbaCartridgeHardwareProfile = GbaCartridgeHardwareProfile::new(false, false, false, false, true);

const KNOWN_TITLE_OVERRIDES: &[GbaCartridgeTitleOverride] = &[
    GbaCartridgeTitleOverride::new(*b"U3IJ", Some(GbaCartridgeSaveType::Eeprom), EEPROM_RTC_LIGHT_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"U3IE", Some(GbaCartridgeSaveType::Eeprom), EEPROM_RTC_LIGHT_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"U3IP", Some(GbaCartridgeSaveType::Eeprom), EEPROM_RTC_LIGHT_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"U32J", Some(GbaCartridgeSaveType::Eeprom), EEPROM_RTC_LIGHT_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"U32E", Some(GbaCartridgeSaveType::Eeprom), EEPROM_RTC_LIGHT_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"U32P", Some(GbaCartridgeSaveType::Eeprom), EEPROM_RTC_LIGHT_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"U33J", Some(GbaCartridgeSaveType::Eeprom), EEPROM_RTC_LIGHT_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"BLJJ", Some(GbaCartridgeSaveType::Flash512), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"BLJK", Some(GbaCartridgeSaveType::Flash512), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"BLVJ", Some(GbaCartridgeSaveType::Flash512), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXVJ", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXVE", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXVP", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXVI", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXVS", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXVD", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXVF", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXPJ", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXPE", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXPP", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXPI", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXPS", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXPD", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"AXPF", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"BPEJ", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"BPEE", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"BPEP", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"BPEI", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"BPES", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"BPED", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"BPEF", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"BR4J", Some(GbaCartridgeSaveType::Flash512), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"BKAJ", Some(GbaCartridgeSaveType::Flash1M), FLASH_RTC_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"V49J", Some(GbaCartridgeSaveType::Sram), SRAM_RUMBLE_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"V49E", Some(GbaCartridgeSaveType::Sram), SRAM_RUMBLE_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"V49P", Some(GbaCartridgeSaveType::Sram), SRAM_RUMBLE_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"2GBP", Some(GbaCartridgeSaveType::Sram), SRAM_RUMBLE_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"RZWJ", Some(GbaCartridgeSaveType::Sram), SRAM_RUMBLE_GYRO_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"RZWE", Some(GbaCartridgeSaveType::Sram), SRAM_RUMBLE_GYRO_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"RZWP", Some(GbaCartridgeSaveType::Sram), SRAM_RUMBLE_GYRO_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"KHPJ", Some(GbaCartridgeSaveType::Eeprom), EEPROM_TILT_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"KYGJ", Some(GbaCartridgeSaveType::Eeprom), EEPROM_TILT_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"KYGE", Some(GbaCartridgeSaveType::Eeprom), EEPROM_TILT_HARDWARE_PROFILE),
    GbaCartridgeTitleOverride::new(*b"KYGP", Some(GbaCartridgeSaveType::Eeprom), EEPROM_TILT_HARDWARE_PROFILE),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeDetection {
    hardware_profile: GbaCartridgeHardwareProfile,
    save_type: Option<GbaCartridgeSaveType>,
}

impl GbaCartridgeDetection {
    pub(crate) fn detect(
        rom_bytes: &[u8],
        header: &GbaCartridgeHeader,
    ) -> Self {
        let known_title_override = find_known_title_override(header.game_code());
        Self {
            hardware_profile: detect_hardware_profile(rom_bytes, known_title_override),
            save_type: detect_save_type(rom_bytes, known_title_override),
        }
    }

    pub(crate) const fn hardware_profile(self) -> GbaCartridgeHardwareProfile {
        self.hardware_profile
    }

    pub(crate) const fn save_type(self) -> Option<GbaCartridgeSaveType> {
        self.save_type
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaCartridgeTitleOverride {
    game_code: [u8; 4],
    hardware_profile: GbaCartridgeHardwareProfile,
    save_type: Option<GbaCartridgeSaveType>,
}

impl GbaCartridgeTitleOverride {
    const fn new(
        game_code: [u8; 4],
        save_type: Option<GbaCartridgeSaveType>,
        hardware_profile: GbaCartridgeHardwareProfile,
    ) -> Self {
        Self {
            game_code,
            hardware_profile,
            save_type,
        }
    }

    const fn hardware_profile(self) -> GbaCartridgeHardwareProfile {
        self.hardware_profile
    }

    const fn save_type(self) -> Option<GbaCartridgeSaveType> {
        self.save_type
    }
}

fn detect_hardware_profile(
    rom_bytes: &[u8],
    known_title_override: Option<GbaCartridgeTitleOverride>,
) -> GbaCartridgeHardwareProfile {
    let hardware_profile = known_title_override
        .map(GbaCartridgeTitleOverride::hardware_profile)
        .unwrap_or_default();

    if rom_contains_signature(rom_bytes, RTC_SIGNATURES[0]) {
        return hardware_profile.with_rtc_enabled();
    }

    hardware_profile
}

fn detect_save_type(
    rom_bytes: &[u8],
    known_title_override: Option<GbaCartridgeTitleOverride>,
) -> Option<GbaCartridgeSaveType> {
    detect_save_type_from_signature(rom_bytes).or_else(|| known_title_override.and_then(GbaCartridgeTitleOverride::save_type))
}

fn detect_save_type_from_signature(rom_bytes: &[u8]) -> Option<GbaCartridgeSaveType> {
    SAVE_SIGNATURES
        .iter()
        .find_map(|(signature_bytes, save_type)| rom_contains_signature(rom_bytes, signature_bytes).then_some(*save_type))
}

fn find_known_title_override(game_code: &[u8; 4]) -> Option<GbaCartridgeTitleOverride> {
    KNOWN_TITLE_OVERRIDES
        .iter()
        .find(|known_title_override| &known_title_override.game_code == game_code)
        .copied()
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
