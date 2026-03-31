use emulation_gba_cartridge::{GbaCartridgeHeader, GbaCartridgeSaveType};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaCartridgeOverride {
    provision_rtc_backed_gpio: bool,
    provisioned_save_type: Option<GbaProvisionedSaveType>,
}

impl GbaCartridgeOverride {
    const fn new(provisioned_save_type: Option<GbaProvisionedSaveType>) -> Self {
        Self {
            provision_rtc_backed_gpio: false,
            provisioned_save_type,
        }
    }

    const fn with_rtc_backed_gpio(mut self) -> Self {
        self.provision_rtc_backed_gpio = true;
        self
    }

    pub(super) const fn provisioned_save_type(self) -> Option<Option<GbaCartridgeSaveType>> {
        match self.provisioned_save_type {
            Some(provisioned_save_type) => Some(provisioned_save_type.as_save_type()),
            None => None,
        }
    }

    pub(super) const fn provision_rtc_backed_gpio(self) -> bool {
        self.provision_rtc_backed_gpio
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

const CARTRIDGE_OVERRIDES: &[([u8; 4], GbaCartridgeOverride)] = &[
    (*b"AWRE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512))),
    (*b"AWRP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512))),
    (*b"AW2E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512))),
    (*b"AW2P", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512))),
    (*b"U3IJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_rtc_backed_gpio()),
    (*b"U3IE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_rtc_backed_gpio()),
    (*b"U3IP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_rtc_backed_gpio()),
    (*b"U32J", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_rtc_backed_gpio()),
    (*b"U32E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_rtc_backed_gpio()),
    (*b"U32P", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_rtc_backed_gpio()),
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
    (*b"V49J", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram))),
    (*b"V49E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram))),
    (*b"V49P", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram))),
    (*b"PEAJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"PSAJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"PSAE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"AFXE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512))),
    (*b"BFTJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"2GBP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram))),
    (*b"AI2E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::None))),
    (*b"AI2P", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::None))),
    (*b"BGWJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M))),
    (*b"AGFE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512))),
    (*b"KHPJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (
        *b"BLJJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512)).with_rtc_backed_gpio(),
    ),
    (
        *b"BLJK",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512)).with_rtc_backed_gpio(),
    ),
    (
        *b"BLVJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512)).with_rtc_backed_gpio(),
    ),
    (*b"AREE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram))),
    (*b"AZCE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram))),
    (*b"BSME", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (
        *b"AXVJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXVE",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXVP",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXVI",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXVS",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXVD",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXVF",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXPJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXPE",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXPP",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXPI",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXPS",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXPD",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"AXPF",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"BPEJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"BPEE",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"BPEP",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"BPEI",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"BPES",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"BPED",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (
        *b"BPEF",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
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
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash512)).with_rtc_backed_gpio(),
    ),
    (*b"AR8E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"AROP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (
        *b"BKAJ",
        GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio(),
    ),
    (*b"U33J", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)).with_rtc_backed_gpio()),
    (*b"ASLE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::None))),
    (*b"ASLF", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::None))),
    (*b"AA2J", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"AA2E", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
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
    (*b"RZWJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram))),
    (*b"RZWE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram))),
    (*b"RZWP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Sram))),
    (*b"KYGJ", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"KYGE", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"KYGP", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
    (*b"TCHK", GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom))),
];

pub(super) fn lookup_cartridge_override(header: &GbaCartridgeHeader) -> Option<GbaCartridgeOverride> {
    let game_code = *header.game_code();

    for (overridden_game_code, cartridge_override) in CARTRIDGE_OVERRIDES {
        if *overridden_game_code == game_code {
            return Some(*cartridge_override);
        }
    }

    // Classic NES Series carts commonly omit the EEPROM signature but consistently use an `F***` game code.
    if game_code[0] == b'F' {
        return Some(GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Eeprom)));
    }

    None
}

#[cfg(test)]
mod tests {
    use emulation_gba_cartridge::{GbaCartridgeHeader, GbaCartridgeSaveType};

    use super::{GbaCartridgeOverride, GbaProvisionedSaveType, lookup_cartridge_override};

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
            Some(GbaCartridgeOverride::new(Some(GbaProvisionedSaveType::Flash1M)).with_rtc_backed_gpio())
        );
        assert_eq!(cartridge_override.unwrap().provisioned_save_type(), Some(Some(GbaCartridgeSaveType::Flash1M)));
    }

    #[test]
    fn supports_force_none_overrides_for_known_game_codes() {
        let header = build_test_header(*b"AI2E");

        let cartridge_override = lookup_cartridge_override(&header);

        assert_eq!(cartridge_override.unwrap().provisioned_save_type(), Some(None));
        assert!(!cartridge_override.unwrap().provision_rtc_backed_gpio());
    }

    #[test]
    fn falls_back_to_classic_nes_game_code_prefix_detection() {
        let header = build_test_header(*b"FMBE");

        let cartridge_override = lookup_cartridge_override(&header);

        assert_eq!(cartridge_override.unwrap().provisioned_save_type(), Some(Some(GbaCartridgeSaveType::Eeprom)));
        assert!(!cartridge_override.unwrap().provision_rtc_backed_gpio());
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
