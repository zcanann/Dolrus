use common_errors::DolrusError;
use emulation_common_serialization::{SerializationFormatVersion, SerializationSectionHeader};
use emulation_gba_machine::GbaMachine;

pub const GBA_MULTIBOOT_STATE_SECTION_NAME: &str = "gba.multiboot";

const GBA_MULTIBOOT_STATE_SECTION_FORMAT_VERSION: u16 = 1;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaMultibootStateSection {
    payload_bytes: Option<Vec<u8>>,
}

impl GbaMultibootStateSection {
    pub fn capture_from_machine(machine: &GbaMachine) -> Result<Self, DolrusError> {
        Ok(Self {
            payload_bytes: machine.staged_multiboot_payload_bytes()?,
        })
    }

    pub fn apply_to_machine(
        &self,
        machine: &mut GbaMachine,
    ) -> Result<(), DolrusError> {
        let current_payload_bytes = machine.staged_multiboot_payload_bytes()?;

        let Some(payload_bytes) = self.payload_bytes.as_deref() else {
            if current_payload_bytes.is_some() {
                return Err(DolrusError::new(
                    "gba multiboot state section cannot clear an already staged multiboot payload; apply it to a machine without staged multiboot media instead",
                ));
            }

            return Ok(());
        };

        machine.load_multiboot_payload_bytes(payload_bytes)
    }

    pub fn section_header() -> SerializationSectionHeader {
        SerializationSectionHeader::new(
            GBA_MULTIBOOT_STATE_SECTION_NAME,
            SerializationFormatVersion::new(GBA_MULTIBOOT_STATE_SECTION_FORMAT_VERSION),
        )
    }

    pub fn payload_bytes(&self) -> Option<&[u8]> {
        self.payload_bytes.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::GBA_MULTIBOOT_STATE_SECTION_NAME;
    use super::GbaMultibootStateSection;
    use emulation_gba_machine::{GbaMachine, GbaMachineBootPath};

    #[test]
    fn uses_a_stable_section_header() {
        let section_header = GbaMultibootStateSection::section_header();

        assert_eq!(section_header.section_name, GBA_MULTIBOOT_STATE_SECTION_NAME);
        assert_eq!(section_header.format_version.value(), 1);
    }

    #[test]
    fn captures_empty_multiboot_state_from_a_blank_machine() {
        let machine = GbaMachine::new().unwrap();

        let state_section = GbaMultibootStateSection::capture_from_machine(&machine).unwrap();

        assert_eq!(state_section.payload_bytes(), None);
    }

    #[test]
    fn captures_and_restores_staged_multiboot_payload_bytes() {
        let multiboot_payload_bytes = build_test_arm_data_processing_multiboot_payload();
        let mut source_machine = GbaMachine::new().unwrap();
        source_machine
            .load_multiboot_payload_bytes(&multiboot_payload_bytes)
            .unwrap();

        let state_section = GbaMultibootStateSection::capture_from_machine(&source_machine).unwrap();

        assert_eq!(state_section.payload_bytes(), Some(multiboot_payload_bytes.as_slice()));

        let mut restored_machine = GbaMachine::new().unwrap();
        state_section.apply_to_machine(&mut restored_machine).unwrap();

        assert_eq!(
            restored_machine.staged_multiboot_payload_bytes().unwrap(),
            Some(multiboot_payload_bytes.clone())
        );
        assert_eq!(restored_machine.initialize_loaded_program_entry().unwrap(), GbaMachineBootPath::Multiboot);

        let executed_instruction_count = step_machine_until_executed_arm7tdmi_instruction_count(&mut restored_machine, 1);
        assert_eq!(executed_instruction_count, 1);
        assert_eq!(
            restored_machine
                .arm7tdmi_register_file()
                .read_register(0)
                .unwrap(),
            1
        );
    }

    #[test]
    fn apply_rejects_clearing_an_existing_staged_multiboot_payload() {
        let state_section = GbaMultibootStateSection::capture_from_machine(&GbaMachine::new().unwrap()).unwrap();
        let mut restored_machine = GbaMachine::new().unwrap();
        restored_machine
            .load_multiboot_payload_bytes(&build_test_arm_data_processing_multiboot_payload())
            .unwrap();

        let apply_error = state_section
            .apply_to_machine(&mut restored_machine)
            .unwrap_err();

        assert_eq!(
            apply_error.message(),
            "gba multiboot state section cannot clear an already staged multiboot payload; apply it to a machine without staged multiboot media instead"
        );
    }

    fn build_test_arm_data_processing_multiboot_payload() -> Vec<u8> {
        [0xE3A0_0001u32, 0xE280_0002]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect()
    }

    fn step_machine_until_executed_arm7tdmi_instruction_count(
        machine: &mut GbaMachine,
        target_instruction_count: u32,
    ) -> u32 {
        let mut executed_instruction_count = 0u32;

        for _step_index in 0..128 {
            if executed_instruction_count >= target_instruction_count {
                break;
            }

            let step_outcome = machine.step(1).unwrap();
            executed_instruction_count += step_outcome.executed_arm7tdmi_instruction_count();
        }

        assert_eq!(executed_instruction_count, target_instruction_count);
        executed_instruction_count
    }
}
