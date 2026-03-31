use emulation_gba_cartridge::{GbaCartridgeHeader, GbaCartridgeSaveType};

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

const SAVE_TYPE_OVERRIDES: &[([u8; 4], GbaProvisionedSaveType)] = &[
    (*b"AWRE", GbaProvisionedSaveType::Flash512),
    (*b"AWRP", GbaProvisionedSaveType::Flash512),
    (*b"AW2E", GbaProvisionedSaveType::Flash512),
    (*b"AW2P", GbaProvisionedSaveType::Flash512),
    (*b"U3IJ", GbaProvisionedSaveType::Eeprom),
    (*b"U3IE", GbaProvisionedSaveType::Eeprom),
    (*b"U3IP", GbaProvisionedSaveType::Eeprom),
    (*b"U32J", GbaProvisionedSaveType::Eeprom),
    (*b"U32E", GbaProvisionedSaveType::Eeprom),
    (*b"U32P", GbaProvisionedSaveType::Eeprom),
    (*b"AC8J", GbaProvisionedSaveType::Eeprom),
    (*b"AC8E", GbaProvisionedSaveType::Eeprom),
    (*b"AC8P", GbaProvisionedSaveType::Eeprom),
    (*b"BDKJ", GbaProvisionedSaveType::Eeprom),
    (*b"ALGP", GbaProvisionedSaveType::Eeprom),
    (*b"ALFJ", GbaProvisionedSaveType::Eeprom),
    (*b"ALFE", GbaProvisionedSaveType::Eeprom),
    (*b"ALFP", GbaProvisionedSaveType::Eeprom),
    (*b"BDBE", GbaProvisionedSaveType::Eeprom),
    (*b"BDBP", GbaProvisionedSaveType::Eeprom),
    (*b"V49J", GbaProvisionedSaveType::Sram),
    (*b"V49E", GbaProvisionedSaveType::Sram),
    (*b"V49P", GbaProvisionedSaveType::Sram),
    (*b"PEAJ", GbaProvisionedSaveType::Flash1M),
    (*b"PSAJ", GbaProvisionedSaveType::Flash1M),
    (*b"PSAE", GbaProvisionedSaveType::Flash1M),
    (*b"AFXE", GbaProvisionedSaveType::Flash512),
    (*b"BFTJ", GbaProvisionedSaveType::Flash1M),
    (*b"2GBP", GbaProvisionedSaveType::Sram),
    (*b"AI2E", GbaProvisionedSaveType::None),
    (*b"AI2P", GbaProvisionedSaveType::None),
    (*b"BGWJ", GbaProvisionedSaveType::Flash1M),
    (*b"AGFE", GbaProvisionedSaveType::Flash512),
    (*b"KHPJ", GbaProvisionedSaveType::Eeprom),
    (*b"BLJJ", GbaProvisionedSaveType::Flash512),
    (*b"BLJK", GbaProvisionedSaveType::Flash512),
    (*b"BLVJ", GbaProvisionedSaveType::Flash512),
    (*b"AREE", GbaProvisionedSaveType::Sram),
    (*b"AZCE", GbaProvisionedSaveType::Sram),
    (*b"BSME", GbaProvisionedSaveType::Eeprom),
    (*b"AXVJ", GbaProvisionedSaveType::Flash1M),
    (*b"AXVE", GbaProvisionedSaveType::Flash1M),
    (*b"AXVP", GbaProvisionedSaveType::Flash1M),
    (*b"AXVI", GbaProvisionedSaveType::Flash1M),
    (*b"AXVS", GbaProvisionedSaveType::Flash1M),
    (*b"AXVD", GbaProvisionedSaveType::Flash1M),
    (*b"AXVF", GbaProvisionedSaveType::Flash1M),
    (*b"AXPJ", GbaProvisionedSaveType::Flash1M),
    (*b"AXPE", GbaProvisionedSaveType::Flash1M),
    (*b"AXPP", GbaProvisionedSaveType::Flash1M),
    (*b"AXPI", GbaProvisionedSaveType::Flash1M),
    (*b"AXPS", GbaProvisionedSaveType::Flash1M),
    (*b"AXPD", GbaProvisionedSaveType::Flash1M),
    (*b"AXPF", GbaProvisionedSaveType::Flash1M),
    (*b"BPEJ", GbaProvisionedSaveType::Flash1M),
    (*b"BPEE", GbaProvisionedSaveType::Flash1M),
    (*b"BPEP", GbaProvisionedSaveType::Flash1M),
    (*b"BPEI", GbaProvisionedSaveType::Flash1M),
    (*b"BPES", GbaProvisionedSaveType::Flash1M),
    (*b"BPED", GbaProvisionedSaveType::Flash1M),
    (*b"BPEF", GbaProvisionedSaveType::Flash1M),
    (*b"B24E", GbaProvisionedSaveType::Flash1M),
    (*b"B24P", GbaProvisionedSaveType::Flash1M),
    (*b"BPRJ", GbaProvisionedSaveType::Flash1M),
    (*b"BPRE", GbaProvisionedSaveType::Flash1M),
    (*b"BPRP", GbaProvisionedSaveType::Flash1M),
    (*b"BPRI", GbaProvisionedSaveType::Flash1M),
    (*b"BPRS", GbaProvisionedSaveType::Flash1M),
    (*b"BPRD", GbaProvisionedSaveType::Flash1M),
    (*b"BPRF", GbaProvisionedSaveType::Flash1M),
    (*b"BPGJ", GbaProvisionedSaveType::Flash1M),
    (*b"BPGE", GbaProvisionedSaveType::Flash1M),
    (*b"BPGP", GbaProvisionedSaveType::Flash1M),
    (*b"BPGI", GbaProvisionedSaveType::Flash1M),
    (*b"BPGS", GbaProvisionedSaveType::Flash1M),
    (*b"BPGD", GbaProvisionedSaveType::Flash1M),
    (*b"BPGF", GbaProvisionedSaveType::Flash1M),
    (*b"BR4J", GbaProvisionedSaveType::Flash512),
    (*b"AR8E", GbaProvisionedSaveType::Eeprom),
    (*b"AROP", GbaProvisionedSaveType::Eeprom),
    (*b"BKAJ", GbaProvisionedSaveType::Flash1M),
    (*b"U33J", GbaProvisionedSaveType::Eeprom),
    (*b"ASLE", GbaProvisionedSaveType::None),
    (*b"ASLF", GbaProvisionedSaveType::None),
    (*b"AA2J", GbaProvisionedSaveType::Eeprom),
    (*b"AA2E", GbaProvisionedSaveType::Eeprom),
    (*b"A3AJ", GbaProvisionedSaveType::Eeprom),
    (*b"A3AE", GbaProvisionedSaveType::Eeprom),
    (*b"A3AP", GbaProvisionedSaveType::Eeprom),
    (*b"AX4J", GbaProvisionedSaveType::Flash1M),
    (*b"AX4E", GbaProvisionedSaveType::Flash1M),
    (*b"AX4P", GbaProvisionedSaveType::Flash1M),
    (*b"ALUE", GbaProvisionedSaveType::Eeprom),
    (*b"ALUP", GbaProvisionedSaveType::Eeprom),
    (*b"A2YE", GbaProvisionedSaveType::None),
    (*b"BUHJ", GbaProvisionedSaveType::Eeprom),
    (*b"RZWJ", GbaProvisionedSaveType::Sram),
    (*b"RZWE", GbaProvisionedSaveType::Sram),
    (*b"RZWP", GbaProvisionedSaveType::Sram),
    (*b"KYGJ", GbaProvisionedSaveType::Eeprom),
    (*b"KYGE", GbaProvisionedSaveType::Eeprom),
    (*b"KYGP", GbaProvisionedSaveType::Eeprom),
    (*b"TCHK", GbaProvisionedSaveType::Eeprom),
];

pub(super) fn lookup_cartridge_save_type_override(header: &GbaCartridgeHeader) -> Option<Option<GbaCartridgeSaveType>> {
    let game_code = *header.game_code();

    for (overridden_game_code, provisioned_save_type) in SAVE_TYPE_OVERRIDES {
        if *overridden_game_code == game_code {
            return Some(provisioned_save_type.as_save_type());
        }
    }

    // Classic NES Series carts commonly omit the EEPROM signature but consistently use an `F***` game code.
    if game_code[0] == b'F' {
        return Some(Some(GbaCartridgeSaveType::Eeprom));
    }

    None
}

#[cfg(test)]
mod tests {
    use emulation_gba_cartridge::GbaCartridgeHeader;

    use super::lookup_cartridge_save_type_override;

    #[test]
    fn finds_explicit_save_type_overrides_for_known_game_codes() {
        let header = build_test_header(*b"ALGP");

        let provisioned_save_type = lookup_cartridge_save_type_override(&header);

        assert_eq!(provisioned_save_type, Some(Some(emulation_gba_cartridge::GbaCartridgeSaveType::Eeprom)));
    }

    #[test]
    fn supports_force_none_overrides_for_known_game_codes() {
        let header = build_test_header(*b"AI2E");

        let provisioned_save_type = lookup_cartridge_save_type_override(&header);

        assert_eq!(provisioned_save_type, Some(None));
    }

    #[test]
    fn falls_back_to_classic_nes_game_code_prefix_detection() {
        let header = build_test_header(*b"FMBE");

        let provisioned_save_type = lookup_cartridge_save_type_override(&header);

        assert_eq!(provisioned_save_type, Some(Some(emulation_gba_cartridge::GbaCartridgeSaveType::Eeprom)));
    }

    #[test]
    fn leaves_unlisted_game_codes_unmodified() {
        let header = build_test_header(*b"ABCE");

        let provisioned_save_type = lookup_cartridge_save_type_override(&header);

        assert_eq!(provisioned_save_type, None);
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
