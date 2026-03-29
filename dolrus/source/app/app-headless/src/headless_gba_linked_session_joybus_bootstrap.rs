use common_errors::DolrusError;

use crate::headless_gba_linked_session_program_load_files::{HeadlessGbaLinkedSessionProgramLoadFiles, HeadlessOwnedGbaProgramLoadRequest};

const GAME_BOY_PLAYER_JOYBUS_BOOTSTRAP_INSTRUCTION_STEP_COUNT: usize = 8;
const GAME_BOY_PLAYER_JOYBUS_MULTIBOOT_PAYLOAD_BYTES: [u8; 32] = [
    0x01, 0x03, 0xA0, 0xE3, 0x01, 0x0C, 0x80, 0xE2, 0x03, 0x19, 0xA0, 0xE3, 0xB4, 0x13, 0xC0, 0xE1, 0x40, 0x10, 0xA0, 0xE3, 0xB0, 0x14, 0xC0, 0xE1, 0x30, 0x10,
    0xA0, 0xE3, 0xB8, 0x15, 0xC0, 0xE1,
];

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionJoybusBootstrap {
    console_indexes: Vec<usize>,
}

impl HeadlessGbaLinkedSessionJoybusBootstrap {
    pub const fn boot_instruction_step_count() -> usize {
        GAME_BOY_PLAYER_JOYBUS_BOOTSTRAP_INSTRUCTION_STEP_COUNT
    }

    pub fn with_console(
        mut self,
        console_index: usize,
    ) -> Result<Self, DolrusError> {
        match self.console_indexes.binary_search(&console_index) {
            Ok(_) => Err(DolrusError::new(format!(
                "app-headless already has a JoyBus bootstrap console entry for GBA console {console_index}"
            ))),
            Err(insert_index) => {
                self.console_indexes.insert(insert_index, console_index);
                Ok(self)
            }
        }
    }

    pub fn has_bootstrap_consoles(&self) -> bool {
        !self.console_indexes.is_empty()
    }

    pub fn highest_configured_console_index(&self) -> Option<usize> {
        self.console_indexes.last().copied()
    }

    pub fn console_indexes(&self) -> &[usize] {
        &self.console_indexes
    }

    pub fn validate_against_program_load_files(
        &self,
        program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    ) -> Result<(), DolrusError> {
        for console_index in &self.console_indexes {
            if program_load_files.has_boot_media_for_console(*console_index) {
                return Err(media_conflict_error(*console_index));
            }
        }

        Ok(())
    }

    pub fn apply_synthesized_program_load_requests(
        &self,
        owned_program_load_requests: &mut Vec<Option<HeadlessOwnedGbaProgramLoadRequest>>,
    ) -> Result<(), DolrusError> {
        for console_index in &self.console_indexes {
            if owned_program_load_requests.len() <= *console_index {
                owned_program_load_requests.resize(console_index + 1, None);
            }

            let synthesized_program_load_request =
                HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(GAME_BOY_PLAYER_JOYBUS_MULTIBOOT_PAYLOAD_BYTES.to_vec());
            let program_load_request_slot = owned_program_load_requests
                .get_mut(*console_index)
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "app-headless could not allocate a synthesized JoyBus bootstrap load slot for GBA console {console_index}"
                    ))
                })?;

            match program_load_request_slot {
                Some(existing_program_load_request) if *existing_program_load_request == synthesized_program_load_request => continue,
                Some(_) => return Err(media_conflict_error(*console_index)),
                None => {
                    *program_load_request_slot = Some(synthesized_program_load_request);
                }
            }
        }

        Ok(())
    }
}

fn media_conflict_error(console_index: usize) -> DolrusError {
    DolrusError::new(format!(
        "app-headless cannot combine --joybus-bootstrap-console for GBA console {console_index} with explicit program media for that console"
    ))
}

#[cfg(test)]
mod tests {
    use super::HeadlessGbaLinkedSessionJoybusBootstrap;
    use crate::headless_gba_linked_session_program_load_files::{HeadlessGbaLinkedSessionProgramLoadFiles, HeadlessOwnedGbaProgramLoadRequest};

    #[test]
    fn with_console_rejects_duplicate_console_entries() {
        let bootstrap_error = HeadlessGbaLinkedSessionJoybusBootstrap::default()
            .with_console(0)
            .unwrap()
            .with_console(0)
            .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "app-headless already has a JoyBus bootstrap console entry for GBA console 0"
        );
    }

    #[test]
    fn validate_against_program_load_files_rejects_explicit_media_conflicts() {
        let bootstrap_error = HeadlessGbaLinkedSessionJoybusBootstrap::default()
            .with_console(1)
            .unwrap()
            .validate_against_program_load_files(
                &HeadlessGbaLinkedSessionProgramLoadFiles::default()
                    .with_multiboot_ewram_payload_file_path(1, "C:/roms/test.mb")
                    .unwrap(),
            )
            .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "app-headless cannot combine --joybus-bootstrap-console for GBA console 1 with explicit program media for that console"
        );
    }

    #[test]
    fn apply_synthesized_program_load_requests_populates_multiboot_slots_for_targeted_consoles() {
        let mut program_load_request_slots = vec![None, None];

        HeadlessGbaLinkedSessionJoybusBootstrap::default()
            .with_console(1)
            .unwrap()
            .apply_synthesized_program_load_requests(&mut program_load_request_slots)
            .unwrap();

        assert!(program_load_request_slots[0].is_none());
        assert_eq!(
            program_load_request_slots[1]
                .as_ref()
                .unwrap()
                .as_program_load_request()
                .multiboot_ewram_payload_bytes(),
            Some(
                &[
                    0x01, 0x03, 0xA0, 0xE3, 0x01, 0x0C, 0x80, 0xE2, 0x03, 0x19, 0xA0, 0xE3, 0xB4, 0x13, 0xC0, 0xE1, 0x40, 0x10, 0xA0, 0xE3, 0xB0, 0x14, 0xC0,
                    0xE1, 0x30, 0x10, 0xA0, 0xE3, 0xB8, 0x15, 0xC0, 0xE1,
                ][..]
            )
        );
    }

    #[test]
    fn apply_synthesized_program_load_requests_is_idempotent_for_existing_bootstrap_media() {
        let synthesized_request = HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(vec![
            0x01, 0x03, 0xA0, 0xE3, 0x01, 0x0C, 0x80, 0xE2, 0x03, 0x19, 0xA0, 0xE3, 0xB4, 0x13, 0xC0, 0xE1, 0x40, 0x10, 0xA0, 0xE3, 0xB0, 0x14, 0xC0, 0xE1,
            0x30, 0x10, 0xA0, 0xE3, 0xB8, 0x15, 0xC0, 0xE1,
        ]);
        let mut program_load_request_slots = vec![Some(synthesized_request.clone())];

        HeadlessGbaLinkedSessionJoybusBootstrap::default()
            .with_console(0)
            .unwrap()
            .apply_synthesized_program_load_requests(&mut program_load_request_slots)
            .unwrap();

        assert_eq!(program_load_request_slots, vec![Some(synthesized_request)]);
    }

    #[test]
    fn apply_synthesized_program_load_requests_rejects_existing_explicit_media_in_target_slot() {
        let mut program_load_request_slots = vec![Some(
            HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(vec![0xEA, 0x00, 0x00, 0x00]),
        )];

        let bootstrap_error = HeadlessGbaLinkedSessionJoybusBootstrap::default()
            .with_console(0)
            .unwrap()
            .apply_synthesized_program_load_requests(&mut program_load_request_slots)
            .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "app-headless cannot combine --joybus-bootstrap-console for GBA console 0 with explicit program media for that console"
        );
    }

    #[test]
    fn apply_synthesized_program_load_requests_grows_sparse_slots_to_reach_targeted_consoles() {
        let mut program_load_request_slots = Vec::new();

        HeadlessGbaLinkedSessionJoybusBootstrap::default()
            .with_console(2)
            .unwrap()
            .apply_synthesized_program_load_requests(&mut program_load_request_slots)
            .unwrap();

        assert_eq!(program_load_request_slots.len(), 3);
        assert!(program_load_request_slots[0].is_none());
        assert!(program_load_request_slots[1].is_none());
        assert_eq!(
            program_load_request_slots[2]
                .as_ref()
                .unwrap()
                .as_program_load_request()
                .multiboot_ewram_payload_bytes(),
            Some(
                &[
                    0x01, 0x03, 0xA0, 0xE3, 0x01, 0x0C, 0x80, 0xE2, 0x03, 0x19, 0xA0, 0xE3, 0xB4, 0x13, 0xC0, 0xE1, 0x40, 0x10, 0xA0, 0xE3, 0xB0, 0x14, 0xC0,
                    0xE1, 0x30, 0x10, 0xA0, 0xE3, 0xB8, 0x15, 0xC0, 0xE1,
                ][..]
            )
        );
    }
}
