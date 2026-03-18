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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeDetection {
    hardware_profile: GbaCartridgeHardwareProfile,
    save_type: Option<GbaCartridgeSaveType>,
}

impl GbaCartridgeDetection {
    pub(crate) fn detect(
        rom_bytes: &[u8],
        _header: &GbaCartridgeHeader,
    ) -> Self {
        Self {
            hardware_profile: detect_hardware_profile(rom_bytes),
            save_type: detect_save_type(rom_bytes),
        }
    }

    pub(crate) const fn hardware_profile(self) -> GbaCartridgeHardwareProfile {
        self.hardware_profile
    }

    pub(crate) const fn save_type(self) -> Option<GbaCartridgeSaveType> {
        self.save_type
    }
}

fn detect_hardware_profile(rom_bytes: &[u8]) -> GbaCartridgeHardwareProfile {
    if rom_contains_signature(rom_bytes, RTC_SIGNATURES[0]) {
        return GbaCartridgeHardwareProfile::default().with_rtc_enabled();
    }

    GbaCartridgeHardwareProfile::default()
}

fn detect_save_type(rom_bytes: &[u8]) -> Option<GbaCartridgeSaveType> {
    detect_save_type_from_signature(rom_bytes)
}

fn detect_save_type_from_signature(rom_bytes: &[u8]) -> Option<GbaCartridgeSaveType> {
    SAVE_SIGNATURES
        .iter()
        .find_map(|(signature_bytes, save_type)| rom_contains_signature(rom_bytes, signature_bytes).then_some(*save_type))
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
