use common_errors::DolrusError;
use emulation_common_serialization::{SerializationFormatVersion, SerializationSectionHeader};
use emulation_gba_cartridge::GbaCartridgeSaveType;
use emulation_gba_machine::GbaMachine;

pub const GBA_CARTRIDGE_STATE_SECTION_NAME: &str = "gba.cartridge";

const GBA_CARTRIDGE_STATE_SECTION_FORMAT_VERSION: u16 = 1;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaCartridgeStateSection {
    provisioned_save_type: Option<GbaCartridgeSaveType>,
    save_bytes: Option<Vec<u8>>,
}

impl GbaCartridgeStateSection {
    pub fn capture_from_machine(machine: &GbaMachine) -> Result<Self, DolrusError> {
        Ok(Self {
            provisioned_save_type: machine.cartridge_provisioned_save_type()?,
            save_bytes: machine.cartridge_save_bytes()?,
        })
    }

    pub fn apply_to_machine(
        &self,
        machine: &mut GbaMachine,
    ) -> Result<(), DolrusError> {
        let current_save_type = machine.cartridge_provisioned_save_type()?;
        let current_save_bytes = machine.cartridge_save_bytes()?;

        let Some(save_bytes) = self.save_bytes.as_deref() else {
            if current_save_type.is_some() || current_save_bytes.is_some() {
                return Err(DolrusError::new(
                    "gba cartridge state section cannot clear already provisioned cartridge save storage; apply it to a freshly loaded machine instead",
                ));
            }

            if self.provisioned_save_type.is_some() {
                return Err(DolrusError::new(
                    "gba cartridge state section cannot provision cartridge save storage without serialized save bytes",
                ));
            }

            return Ok(());
        };

        machine.load_cartridge_save_bytes(save_bytes)?;

        if let Some(expected_save_type) = self.provisioned_save_type {
            let applied_save_type = machine.cartridge_provisioned_save_type()?;
            if applied_save_type != Some(expected_save_type) {
                return Err(DolrusError::new(format!(
                    "gba cartridge state section expected provisioned save type {:?} after apply but the machine reported {:?}",
                    expected_save_type, applied_save_type
                )));
            }
        }

        Ok(())
    }

    pub fn section_header() -> SerializationSectionHeader {
        SerializationSectionHeader::new(
            GBA_CARTRIDGE_STATE_SECTION_NAME,
            SerializationFormatVersion::new(GBA_CARTRIDGE_STATE_SECTION_FORMAT_VERSION),
        )
    }

    pub const fn provisioned_save_type(&self) -> Option<GbaCartridgeSaveType> {
        self.provisioned_save_type
    }

    pub fn save_bytes(&self) -> Option<&[u8]> {
        self.save_bytes.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::GBA_CARTRIDGE_STATE_SECTION_NAME;
    use super::GbaCartridgeStateSection;
    use emulation_gba_cartridge::{GbaCartridgeHeader, GbaCartridgeSaveType};
    use emulation_gba_machine::GbaMachine;

    #[test]
    fn uses_a_stable_section_header() {
        let section_header = GbaCartridgeStateSection::section_header();

        assert_eq!(section_header.section_name, GBA_CARTRIDGE_STATE_SECTION_NAME);
        assert_eq!(section_header.format_version.value(), 1);
    }

    #[test]
    fn captures_empty_cartridge_state_from_a_blank_machine() {
        let machine = GbaMachine::new().unwrap();

        let state_section = GbaCartridgeStateSection::capture_from_machine(&machine).unwrap();

        assert_eq!(state_section.provisioned_save_type(), None);
        assert_eq!(state_section.save_bytes(), None);
    }

    #[test]
    fn captures_and_restores_sram_backed_cartridge_state() {
        let rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"SRAM_V");
        let mut save_bytes = vec![0xFF; 0x0000_8000];
        save_bytes[0x1234] = 0x5A;
        save_bytes[0x7FFF] = 0xC3;

        let mut source_machine = GbaMachine::new().unwrap();
        source_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        source_machine.load_cartridge_save_bytes(&save_bytes).unwrap();

        let state_section = GbaCartridgeStateSection::capture_from_machine(&source_machine).unwrap();

        assert_eq!(state_section.provisioned_save_type(), Some(GbaCartridgeSaveType::Sram));
        assert_eq!(state_section.save_bytes(), Some(save_bytes.as_slice()));

        let mut restored_machine = GbaMachine::new().unwrap();
        restored_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        state_section.apply_to_machine(&mut restored_machine).unwrap();

        assert_eq!(restored_machine.cartridge_provisioned_save_type().unwrap(), Some(GbaCartridgeSaveType::Sram));
        assert_eq!(restored_machine.cartridge_save_bytes().unwrap(), Some(save_bytes));
    }

    #[test]
    fn captures_and_restores_signatureless_eeprom_state() {
        let rom_bytes = build_test_cartridge_rom(0x0002_0000);
        let mut save_bytes = vec![0xFF; 0x0000_0200];
        save_bytes[0x0000..0x0008].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF, 0x11, 0x22, 0x33, 0x44]);

        let mut source_machine = GbaMachine::new().unwrap();
        source_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        source_machine.load_cartridge_save_bytes(&save_bytes).unwrap();

        let state_section = GbaCartridgeStateSection::capture_from_machine(&source_machine).unwrap();

        assert_eq!(state_section.provisioned_save_type(), Some(GbaCartridgeSaveType::Eeprom));
        assert_eq!(state_section.save_bytes(), Some(save_bytes.as_slice()));

        let mut restored_machine = GbaMachine::new().unwrap();
        restored_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        state_section.apply_to_machine(&mut restored_machine).unwrap();

        assert_eq!(restored_machine.cartridge_provisioned_save_type().unwrap(), Some(GbaCartridgeSaveType::Eeprom));
        assert_eq!(restored_machine.cartridge_save_bytes().unwrap(), Some(save_bytes));
    }

    #[test]
    fn apply_rejects_incompatible_target_cartridge_save_hardware() {
        let sram_rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"SRAM_V");
        let eeprom_rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"EEPROM_V");
        let save_bytes = vec![0xFF; 0x0000_8000];

        let mut source_machine = GbaMachine::new().unwrap();
        source_machine
            .load_cartridge_rom_bytes(&sram_rom_bytes)
            .unwrap();
        source_machine.load_cartridge_save_bytes(&save_bytes).unwrap();

        let state_section = GbaCartridgeStateSection::capture_from_machine(&source_machine).unwrap();
        let mut restored_machine = GbaMachine::new().unwrap();
        restored_machine
            .load_cartridge_rom_bytes(&eeprom_rom_bytes)
            .unwrap();

        let apply_error = state_section
            .apply_to_machine(&mut restored_machine)
            .unwrap_err();

        assert_eq!(
            apply_error.message(),
            "gba cartridge save data length 32768 bytes is incompatible with detected Eeprom save storage"
        );
    }

    fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; rom_byte_count];

        rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00B3] = 0x00;
        rom_bytes[0x00B4] = 0x00;
        rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
        rom_bytes[0x00BC] = 3;
        rom_bytes[0x00BD] = GbaCartridgeHeader::compute_checksum_from_rom_bytes(&rom_bytes).unwrap();

        rom_bytes
    }

    fn build_test_cartridge_rom_with_save_signature(
        rom_byte_count: usize,
        save_signature: &[u8],
    ) -> Vec<u8> {
        let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
        rom_bytes[0x0100..0x0100 + save_signature.len()].copy_from_slice(save_signature);

        rom_bytes
    }
}
