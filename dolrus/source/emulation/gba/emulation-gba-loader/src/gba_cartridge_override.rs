use emulation_gba_cartridge::{GbaCartridgeHeader, GbaCartridgeSaveType};

use crate::gba_cartridge_hardware_feature::GbaCartridgeHardwareFeature;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaCartridgeOverride {
    required_hardware_features: &'static [GbaCartridgeHardwareFeature],
    provisioned_save_type: Option<GbaProvisionedSaveType>,
}

impl GbaCartridgeOverride {
    const fn new(provisioned_save_type: Option<GbaProvisionedSaveType>) -> Self {
        Self {
            required_hardware_features: HARDWARE_NONE,
            provisioned_save_type,
        }
    }

    const fn with_hardware_features(
        mut self,
        required_hardware_features: &'static [GbaCartridgeHardwareFeature],
    ) -> Self {
        self.required_hardware_features = required_hardware_features;
        self
    }

    pub(super) const fn provisioned_save_type(self) -> Option<Option<GbaCartridgeSaveType>> {
        match self.provisioned_save_type {
            Some(provisioned_save_type) => Some(provisioned_save_type.as_save_type()),
            None => None,
        }
    }

    pub(super) const fn required_hardware_features(self) -> &'static [GbaCartridgeHardwareFeature] {
        self.required_hardware_features
    }

    pub(super) fn requires_rtc_backed_gpio(self) -> bool {
        self.required_hardware_features
            .contains(&GbaCartridgeHardwareFeature::RtcBackedGpio)
    }

    pub(super) fn requires_light_sensor(self) -> bool {
        self.required_hardware_features
            .contains(&GbaCartridgeHardwareFeature::LightSensor)
    }

    pub(super) fn requires_gyro_sensor(self) -> bool {
        self.required_hardware_features
            .contains(&GbaCartridgeHardwareFeature::GyroSensor)
    }

    pub(super) fn requires_e_reader(self) -> bool {
        self.required_hardware_features
            .contains(&GbaCartridgeHardwareFeature::EReader)
    }

    pub(super) fn requires_rumble(self) -> bool {
        self.required_hardware_features
            .contains(&GbaCartridgeHardwareFeature::Rumble)
    }

    pub(super) fn requires_tilt_sensor(self) -> bool {
        self.required_hardware_features
            .contains(&GbaCartridgeHardwareFeature::TiltSensor)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaProvisionedSaveType {
    None,
    Eeprom,
    Flash512,
    Flash1M,
    Sram,
}

impl GbaProvisionedSaveType {
    const fn as_save_type(self) -> Option<GbaCartridgeSaveType> {
        match self {
            Self::None => None,
            Self::Eeprom => Some(GbaCartridgeSaveType::Eeprom),
            Self::Flash512 => Some(GbaCartridgeSaveType::Flash512),
            Self::Flash1M => Some(GbaCartridgeSaveType::Flash1M),
            Self::Sram => Some(GbaCartridgeSaveType::Sram),
        }
    }
}

const HARDWARE_NONE: &[GbaCartridgeHardwareFeature] = &[];
const HARDWARE_RTC: &[GbaCartridgeHardwareFeature] = &[GbaCartridgeHardwareFeature::RtcBackedGpio];
const HARDWARE_RTC_AND_LIGHT_SENSOR: &[GbaCartridgeHardwareFeature] = &[
    GbaCartridgeHardwareFeature::RtcBackedGpio,
    GbaCartridgeHardwareFeature::LightSensor,
];
const HARDWARE_RUMBLE: &[GbaCartridgeHardwareFeature] = &[GbaCartridgeHardwareFeature::Rumble];
const HARDWARE_TILT_SENSOR: &[GbaCartridgeHardwareFeature] = &[GbaCartridgeHardwareFeature::TiltSensor];
const HARDWARE_RUMBLE_AND_GYRO: &[GbaCartridgeHardwareFeature] = &[
    GbaCartridgeHardwareFeature::Rumble,
    GbaCartridgeHardwareFeature::GyroSensor,
];
const HARDWARE_EREADER: &[GbaCartridgeHardwareFeature] = &[GbaCartridgeHardwareFeature::EReader];

const CARTRIDGE_OVERRIDES: &[([u8; 4], GbaCartridgeOverride)] = &[
    (*b"AWRE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512))),
    (*b"AWRP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512))),
    (*b"AW2E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512))),
    (*b"AW2P", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512))),
    (
        *b"U3IJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_hardware_features(HARDWARE_RTC_AND_LIGHT_SENSOR),
    ),
    (
        *b"U3IE",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_hardware_features(HARDWARE_RTC_AND_LIGHT_SENSOR),
    ),
    (
        *b"U3IP",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_hardware_features(HARDWARE_RTC_AND_LIGHT_SENSOR),
    ),
    (
        *b"U32J",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_hardware_features(HARDWARE_RTC_AND_LIGHT_SENSOR),
    ),
    (
        *b"U32E",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_hardware_features(HARDWARE_RTC_AND_LIGHT_SENSOR),
    ),
    (
        *b"U32P",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_hardware_features(HARDWARE_RTC_AND_LIGHT_SENSOR),
    ),
    (*b"AC8J", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"AC8E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"AC8P", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"BDKJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"ALGP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"ALFJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"ALFE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"ALFP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"BDBE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"BDBP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (
        *b"V49J",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram)).with_hardware_features(HARDWARE_RUMBLE),
    ),
    (
        *b"V49E",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram)).with_hardware_features(HARDWARE_RUMBLE),
    ),
    (
        *b"V49P",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram)).with_hardware_features(HARDWARE_RUMBLE),
    ),
    (
        *b"PEAJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_EREADER),
    ),
    (
        *b"PSAJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_EREADER),
    ),
    (
        *b"PSAE",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_EREADER),
    ),
    (*b"AFXE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512))),
    (*b"BFTJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (
        *b"2GBP",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram)).with_hardware_features(HARDWARE_RUMBLE),
    ),
    (*b"AI2E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::None))),
    (*b"AI2P", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::None))),
    (*b"BGWJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"AGFE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512))),
    (
        *b"KHPJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_hardware_features(HARDWARE_TILT_SENSOR),
    ),
    (
        *b"BLJJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"BLJK",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"BLVJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512)).with_hardware_features(HARDWARE_RTC),
    ),
    (*b"AREE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram))),
    (*b"AZCE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram))),
    (*b"BSME", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (
        *b"AXVJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXVE",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXVP",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXVI",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXVS",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXVD",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXVF",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXPJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXPE",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXPP",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXPI",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXPS",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXPD",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"AXPF",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"BPEJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"BPEE",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"BPEP",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"BPEI",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"BPES",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"BPED",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"BPEF",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (*b"B24E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"B24P", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPRJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPRE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPRP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPRI", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPRS", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPRD", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPRF", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPGJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPGE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPGP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPGI", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPGS", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPGD", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"BPGF", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (
        *b"BR4J",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512)).with_hardware_features(HARDWARE_RTC),
    ),
    (*b"AR8E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"AROP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (
        *b"BKAJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC),
    ),
    (
        *b"U33J",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_hardware_features(HARDWARE_RTC_AND_LIGHT_SENSOR),
    ),
    (*b"ASLE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::None))),
    (*b"ASLF", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::None))),
    (*b"AA2J", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"AA2E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"AA2P", GbaCartridgeOverride::new(None)),
    (*b"A3AJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"A3AE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"A3AP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"AX4J", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"AX4E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"AX4P", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"ALUE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"ALUP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"A2YE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::None))),
    (*b"BUHJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (
        *b"RZWJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram)).with_hardware_features(HARDWARE_RUMBLE_AND_GYRO),
    ),
    (
        *b"RZWE",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram)).with_hardware_features(HARDWARE_RUMBLE_AND_GYRO),
    ),
    (
        *b"RZWP",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram)).with_hardware_features(HARDWARE_RUMBLE_AND_GYRO),
    ),
    (
        *b"KYGJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_hardware_features(HARDWARE_TILT_SENSOR),
    ),
    (
        *b"KYGE",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_hardware_features(HARDWARE_TILT_SENSOR),
    ),
    (
        *b"KYGP",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_hardware_features(HARDWARE_TILT_SENSOR),
    ),
    (*b"TCHK", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
];

pub(super) fn lookup_cartridge_override(header: &GbaCartridgeHeader) -> Option<GbaCartridgeOverride> {
    let game_code = *header.game_code();

    for (overridden_game_code, cartridge_override) in CARTRIDGE_OVERRIDES {
        if *overridden_game_code == game_code {
            return Some(*cartridge_override);
        }
    }

    if game_code[0] == b'F' {
        return Some(GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)));
    }

    None
}

#[cfg(test)]
mod tests {
    use emulation_gba_cartridge::{GbaCartridgeHeader, GbaCartridgeSaveType};

    use crate::GbaCartridgeHardwareFeature;

    use super::{GbaCartridgeOverride, GbaProvisionedSaveType, HARDWARE_RTC, lookup_cartridge_override};

    #[test]
    fn finds_explicit_save_type_overrides_for_known_game_codes() {
        let header = build_test_header(*b"ALGP");

        let cartridge_override = lookup_cartridge_override(&header);

        assert_eq!(cartridge_override, Some(GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))));
    }

    #[test]
    fn finds_rtc_backed_overrides_for_known_game_codes() {
        let header = build_test_header(*b"AXVE");

        let cartridge_override = lookup_cartridge_override(&header);

        assert_eq!(
            cartridge_override,
            Some(GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_hardware_features(HARDWARE_RTC))
        );
        assert_eq!(cartridge_override.unwrap().provisioned_save_type(), Some(Some(GbaCartridgeSaveType::Flash1M)));
        assert_eq!(
            cartridge_override.unwrap().required_hardware_features(),
            [GbaCartridgeHardwareFeature::RtcBackedGpio]
        );
    }

    #[test]
    fn finds_mixed_supported_and_unsupported_hardware_overrides_for_known_game_codes() {
        let header = build_test_header(*b"U3IE");

        let cartridge_override = lookup_cartridge_override(&header).unwrap();

        assert_eq!(
            cartridge_override.required_hardware_features(),
            [
                GbaCartridgeHardwareFeature::RtcBackedGpio,
                GbaCartridgeHardwareFeature::LightSensor
            ]
        );
        assert!(cartridge_override.requires_rtc_backed_gpio());
        assert!(!cartridge_override.requires_gyro_sensor());
        assert!(!cartridge_override.requires_rumble());
        assert!(!cartridge_override.requires_tilt_sensor());
    }

    #[test]
    fn finds_unsupported_only_hardware_overrides_for_known_game_codes() {
        let header = build_test_header(*b"RZWE");

        let cartridge_override = lookup_cartridge_override(&header).unwrap();

        assert_eq!(
            cartridge_override.required_hardware_features(),
            [
                GbaCartridgeHardwareFeature::Rumble,
                GbaCartridgeHardwareFeature::GyroSensor
            ]
        );
        assert!(!cartridge_override.requires_rtc_backed_gpio());
        assert!(cartridge_override.requires_gyro_sensor());
        assert!(cartridge_override.requires_rumble());
        assert!(!cartridge_override.requires_tilt_sensor());
    }

    #[test]
    fn finds_e_reader_overrides_for_known_game_codes() {
        let header = build_test_header(*b"PSAE");

        let cartridge_override = lookup_cartridge_override(&header).unwrap();

        assert_eq!(cartridge_override.required_hardware_features(), [GbaCartridgeHardwareFeature::EReader]);
        assert!(cartridge_override.requires_e_reader());
        assert!(!cartridge_override.requires_rtc_backed_gpio());
        assert!(!cartridge_override.requires_gyro_sensor());
        assert!(!cartridge_override.requires_rumble());
        assert!(!cartridge_override.requires_tilt_sensor());
    }

    #[test]
    fn supports_force_none_overrides_for_known_game_codes() {
        let header = build_test_header(*b"AI2E");

        let cartridge_override = lookup_cartridge_override(&header);

        assert_eq!(cartridge_override.unwrap().provisioned_save_type(), Some(None));
        assert!(!cartridge_override.unwrap().requires_rtc_backed_gpio());
        assert!(!cartridge_override.unwrap().requires_gyro_sensor());
        assert!(!cartridge_override.unwrap().requires_rumble());
        assert!(!cartridge_override.unwrap().requires_tilt_sensor());
    }

    #[test]
    fn supports_explicit_autodetect_overrides_for_known_game_codes() {
        let header = build_test_header(*b"AA2P");

        let cartridge_override = lookup_cartridge_override(&header);

        assert_eq!(cartridge_override, Some(GbaCartridgeOverride::new(None)));
        assert_eq!(cartridge_override.unwrap().provisioned_save_type(), None);
        assert!(!cartridge_override.unwrap().requires_rtc_backed_gpio());
        assert!(!cartridge_override.unwrap().requires_gyro_sensor());
        assert!(!cartridge_override.unwrap().requires_rumble());
        assert!(!cartridge_override.unwrap().requires_tilt_sensor());
    }

    #[test]
    fn supports_classic_nes_fallback_overrides_for_unlisted_f_game_codes() {
        let header = build_test_header(*b"FMBE");

        let cartridge_override = lookup_cartridge_override(&header);

        assert_eq!(cartridge_override, Some(GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))));
        assert_eq!(cartridge_override.unwrap().provisioned_save_type(), Some(Some(GbaCartridgeSaveType::Eeprom)));
        assert!(!cartridge_override.unwrap().requires_rtc_backed_gpio());
        assert!(!cartridge_override.unwrap().requires_gyro_sensor());
        assert!(!cartridge_override.unwrap().requires_rumble());
        assert!(!cartridge_override.unwrap().requires_tilt_sensor());
    }

    #[test]
    fn leaves_unlisted_game_codes_unmodified() {
        let header = build_test_header(*b"ABCE");

        let cartridge_override = lookup_cartridge_override(&header);

        assert_eq!(cartridge_override, None);
    }

    fn build_test_header(game_code: [u8; 4]) -> GbaCartridgeHeader {
        let mut rom_bytes = vec![0xFF; emulation_gba_cartridge::GBA_CARTRIDGE_HEADER_BYTE_COUNT];
        rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(&game_code);
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00BC] = 3;
        rom_bytes[0x00BD] = GbaCartridgeHeader::compute_checksum_from_rom_bytes(&rom_bytes).unwrap();

        GbaCartridgeHeader::from_rom_bytes(&rom_bytes).unwrap()
    }
}
