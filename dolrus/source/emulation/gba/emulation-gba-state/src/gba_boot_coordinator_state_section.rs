use common_errors::DolrusError;
use emulation_common_serialization::{SerializationFormatVersion, SerializationSectionHeader};
use emulation_gba_machine::{GbaMachine, GbaMachineBootCoordinatorState};

pub const GBA_BOOT_COORDINATOR_STATE_SECTION_NAME: &str = "gba.boot-coordinator";

const GBA_BOOT_COORDINATOR_STATE_SECTION_FORMAT_VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaBootCoordinatorStateSection {
    boot_coordinator_state: GbaMachineBootCoordinatorState,
}

impl GbaBootCoordinatorStateSection {
    pub fn capture_from_machine(machine: &GbaMachine) -> Result<Self, DolrusError> {
        Ok(Self {
            boot_coordinator_state: machine.boot_coordinator_state()?,
        })
    }

    pub fn apply_to_machine(
        &self,
        machine: &mut GbaMachine,
    ) -> Result<(), DolrusError> {
        machine.restore_boot_coordinator_state(self.boot_coordinator_state)
    }

    pub fn section_header() -> SerializationSectionHeader {
        SerializationSectionHeader::new(
            GBA_BOOT_COORDINATOR_STATE_SECTION_NAME,
            SerializationFormatVersion::new(GBA_BOOT_COORDINATOR_STATE_SECTION_FORMAT_VERSION),
        )
    }

    pub const fn boot_coordinator_state(&self) -> GbaMachineBootCoordinatorState {
        self.boot_coordinator_state
    }
}

#[cfg(test)]
mod tests {
    use super::GBA_BOOT_COORDINATOR_STATE_SECTION_NAME;
    use super::GbaBootCoordinatorStateSection;
    use emulation_gba_machine::{GbaMachine, GbaMachineBootCoordinatorState, GbaMachineLowPowerMode};

    const GBA_MULTIBOOT_ENTRY_PROGRAM_COUNTER: u32 = 0x0200_00C8;

    #[test]
    fn uses_a_stable_section_header() {
        let section_header = GbaBootCoordinatorStateSection::section_header();

        assert_eq!(section_header.section_name, GBA_BOOT_COORDINATOR_STATE_SECTION_NAME);
        assert_eq!(section_header.format_version.value(), 1);
    }

    #[test]
    fn captures_blank_boot_coordinator_state() {
        let machine = GbaMachine::new().unwrap();

        let state_section = GbaBootCoordinatorStateSection::capture_from_machine(&machine).unwrap();

        assert_eq!(state_section.boot_coordinator_state(), GbaMachineBootCoordinatorState::new(0, None, None));
    }

    #[test]
    fn captures_and_restores_halted_boot_coordinator_state() {
        let multiboot_payload_bytes = build_test_multiboot_payload();
        let halted_state = GbaMachineBootCoordinatorState::new(1, Some(GbaMachineLowPowerMode::Halt), None);

        let mut source_machine = GbaMachine::new().unwrap();
        source_machine
            .load_multiboot_payload_bytes(&multiboot_payload_bytes)
            .unwrap();
        source_machine.initialize_loaded_program_entry().unwrap();
        source_machine
            .restore_boot_coordinator_state(halted_state)
            .unwrap();

        let state_section = GbaBootCoordinatorStateSection::capture_from_machine(&source_machine).unwrap();

        assert_eq!(state_section.boot_coordinator_state(), halted_state);

        let mut restored_machine = GbaMachine::new().unwrap();
        restored_machine
            .load_multiboot_payload_bytes(&multiboot_payload_bytes)
            .unwrap();
        restored_machine.initialize_loaded_program_entry().unwrap();

        state_section.apply_to_machine(&mut restored_machine).unwrap();

        assert_eq!(restored_machine.boot_coordinator_state().unwrap(), halted_state);

        let step_outcome = restored_machine.step(1).unwrap();

        assert_eq!(step_outcome.executed_arm7tdmi_instruction_count(), 0);
        assert_eq!(
            restored_machine
                .arm7tdmi_register_file()
                .read_register(15)
                .unwrap(),
            GBA_MULTIBOOT_ENTRY_PROGRAM_COUNTER
        );
        assert_eq!(
            restored_machine
                .arm7tdmi_register_file()
                .read_register(0)
                .unwrap(),
            0
        );
    }

    #[test]
    fn apply_rejects_low_power_state_with_a_cleared_post_boot_flag() {
        let multiboot_payload_bytes = build_test_multiboot_payload();
        let state_section = GbaBootCoordinatorStateSection {
            boot_coordinator_state: GbaMachineBootCoordinatorState::new(0, Some(GbaMachineLowPowerMode::Halt), None),
        };
        let mut machine = GbaMachine::new().unwrap();
        machine
            .load_multiboot_payload_bytes(&multiboot_payload_bytes)
            .unwrap();
        machine.initialize_loaded_program_entry().unwrap();

        let apply_error = state_section.apply_to_machine(&mut machine).unwrap_err();

        assert_eq!(
            apply_error.message(),
            "gba boot coordinator state cannot restore a low power mode while the post boot flag is clear"
        );
    }

    #[test]
    fn apply_rejects_pending_irq_delivery_delay_without_a_matching_interrupt() {
        let multiboot_payload_bytes = build_test_multiboot_payload();
        let state_section = GbaBootCoordinatorStateSection {
            boot_coordinator_state: GbaMachineBootCoordinatorState::new(1, None, Some(3)),
        };
        let mut machine = GbaMachine::new().unwrap();
        machine
            .load_multiboot_payload_bytes(&multiboot_payload_bytes)
            .unwrap();
        machine.initialize_loaded_program_entry().unwrap();

        let apply_error = state_section.apply_to_machine(&mut machine).unwrap_err();

        assert_eq!(
            apply_error.message(),
            "gba boot coordinator state cannot restore a pending IRQ delivery delay without an enabled pending interrupt"
        );
    }

    fn build_test_multiboot_payload() -> Vec<u8> {
        [0xE3A0_0001u32, 0xE280_0002]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect()
    }
}
