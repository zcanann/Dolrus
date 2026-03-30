use common_errors::DolrusError;

use crate::headless_gba_linked_session_program_load_files::{HeadlessGbaLinkedSessionProgramLoadFiles, HeadlessOwnedGbaProgramLoadRequest};
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

const GAME_BOY_PLAYER_JOYBUS_BOOTSTRAP_INSTRUCTION_STEP_COUNT: usize = 8;
const GAME_BOY_PLAYER_JOYBUS_MULTIBOOT_PAYLOAD_BYTES: [u8; 32] = [
    0x01, 0x03, 0xA0, 0xE3, 0x01, 0x0C, 0x80, 0xE2, 0x03, 0x19, 0xA0, 0xE3, 0xB4, 0x13, 0xC0, 0xE1, 0x40, 0x10, 0xA0, 0xE3, 0xB0, 0x14, 0xC0, 0xE1, 0x30, 0x10,
    0xA0, 0xE3, 0xB8, 0x15, 0xC0, 0xE1,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget {
    console_index: usize,
}

impl HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget {
    pub const fn new(console_index: usize) -> Self {
        Self { console_index }
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionJoybusBootstrapTarget {
    GameBoyPlayer(HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget),
}

impl From<HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget> for HeadlessGbaLinkedSessionJoybusBootstrapTarget {
    fn from(bootstrap_target: HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget) -> Self {
        Self::GameBoyPlayer(bootstrap_target)
    }
}

impl HeadlessGbaLinkedSessionJoybusBootstrapTarget {
    pub const fn console_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(bootstrap_target) => bootstrap_target.console_index(),
        }
    }

    pub const fn instruction_step_count(&self) -> usize {
        match self {
            Self::GameBoyPlayer(_) => GAME_BOY_PLAYER_JOYBUS_BOOTSTRAP_INSTRUCTION_STEP_COUNT,
        }
    }

    fn synthesized_program_load_request(&self) -> HeadlessOwnedGbaProgramLoadRequest {
        match self {
            Self::GameBoyPlayer(_) => {
                HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(GAME_BOY_PLAYER_JOYBUS_MULTIBOOT_PAYLOAD_BYTES.to_vec())
                    .with_provenance(HeadlessGbaLinkedSessionProgramMediaProvenance::SynthesizedGameBoyPlayerJoybusBootstrap)
            }
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionJoybusBootstrap {
    bootstrap_targets: Vec<HeadlessGbaLinkedSessionJoybusBootstrapTarget>,
}

impl HeadlessGbaLinkedSessionJoybusBootstrap {
    pub fn with_bootstrap_target(
        mut self,
        bootstrap_target: HeadlessGbaLinkedSessionJoybusBootstrapTarget,
    ) -> Result<Self, DolrusError> {
        let console_index = bootstrap_target.console_index();

        match self
            .bootstrap_targets
            .binary_search_by_key(&console_index, HeadlessGbaLinkedSessionJoybusBootstrapTarget::console_index)
        {
            Ok(_) => Err(DolrusError::new(format!(
                "app-headless already has a Game Boy Player JoyBus bootstrap target for GBA console {console_index}"
            ))),
            Err(insert_index) => {
                self.bootstrap_targets.insert(insert_index, bootstrap_target);
                Ok(self)
            }
        }
    }

    pub fn has_bootstrap_targets(&self) -> bool {
        !self.bootstrap_targets.is_empty()
    }

    pub fn highest_configured_console_index(&self) -> Option<usize> {
        self.bootstrap_targets
            .iter()
            .map(HeadlessGbaLinkedSessionJoybusBootstrapTarget::console_index)
            .max()
    }

    pub fn bootstrap_targets(&self) -> &[HeadlessGbaLinkedSessionJoybusBootstrapTarget] {
        &self.bootstrap_targets
    }

    pub fn validate_against_program_load_files(
        &self,
        program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    ) -> Result<(), DolrusError> {
        for bootstrap_target in &self.bootstrap_targets {
            if program_load_files.has_program_load_files_for_console(bootstrap_target.console_index()) {
                return Err(media_conflict_error(bootstrap_target.console_index()));
            }
        }

        Ok(())
    }

    pub fn apply_synthesized_program_load_requests(
        &self,
        owned_program_load_requests: &mut Vec<Option<HeadlessOwnedGbaProgramLoadRequest>>,
    ) -> Result<(), DolrusError> {
        for bootstrap_target in &self.bootstrap_targets {
            let console_index = bootstrap_target.console_index();

            if owned_program_load_requests.len() <= console_index {
                owned_program_load_requests.resize(console_index + 1, None);
            }

            let synthesized_program_load_request = bootstrap_target.synthesized_program_load_request();
            let program_load_request_slot = owned_program_load_requests
                .get_mut(console_index)
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "app-headless could not allocate a synthesized JoyBus bootstrap load slot for GBA console {console_index}"
                    ))
                })?;

            match program_load_request_slot {
                Some(existing_program_load_request) if *existing_program_load_request == synthesized_program_load_request => continue,
                Some(_) => return Err(media_conflict_error(console_index)),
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
        "app-headless cannot combine --game-boy-player-joybus-bootstrap-console for GBA console {console_index} with explicit program media for that console"
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget, HeadlessGbaLinkedSessionJoybusBootstrap, HeadlessGbaLinkedSessionJoybusBootstrapTarget,
    };
    use crate::headless_gba_linked_session_program_load_files::{HeadlessGbaLinkedSessionProgramLoadFiles, HeadlessOwnedGbaProgramLoadRequest};
    use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

    #[test]
    fn with_bootstrap_target_rejects_duplicate_console_entries() {
        let bootstrap_error = HeadlessGbaLinkedSessionJoybusBootstrap::default()
            .with_bootstrap_target(game_boy_player_bootstrap_target(0))
            .unwrap()
            .with_bootstrap_target(game_boy_player_bootstrap_target(0))
            .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "app-headless already has a Game Boy Player JoyBus bootstrap target for GBA console 0"
        );
    }

    #[test]
    fn validate_against_program_load_files_rejects_explicit_media_conflicts() {
        let bootstrap_error = HeadlessGbaLinkedSessionJoybusBootstrap::default()
            .with_bootstrap_target(game_boy_player_bootstrap_target(1))
            .unwrap()
            .validate_against_program_load_files(
                &HeadlessGbaLinkedSessionProgramLoadFiles::default()
                    .with_multiboot_ewram_payload_file_path(1, "C:/roms/test.mb")
                    .unwrap(),
            )
            .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "app-headless cannot combine --game-boy-player-joybus-bootstrap-console for GBA console 1 with explicit program media for that console"
        );
    }

    #[test]
    fn apply_synthesized_program_load_requests_populates_multiboot_slots_for_targeted_consoles() {
        let mut program_load_request_slots = vec![None, None];

        HeadlessGbaLinkedSessionJoybusBootstrap::default()
            .with_bootstrap_target(game_boy_player_bootstrap_target(1))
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
        ])
        .with_provenance(HeadlessGbaLinkedSessionProgramMediaProvenance::SynthesizedGameBoyPlayerJoybusBootstrap);
        let mut program_load_request_slots = vec![Some(synthesized_request.clone())];

        HeadlessGbaLinkedSessionJoybusBootstrap::default()
            .with_bootstrap_target(game_boy_player_bootstrap_target(0))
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
            .with_bootstrap_target(game_boy_player_bootstrap_target(0))
            .unwrap()
            .apply_synthesized_program_load_requests(&mut program_load_request_slots)
            .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "app-headless cannot combine --game-boy-player-joybus-bootstrap-console for GBA console 0 with explicit program media for that console"
        );
    }

    #[test]
    fn apply_synthesized_program_load_requests_grows_sparse_slots_to_reach_targeted_consoles() {
        let mut program_load_request_slots = Vec::new();

        HeadlessGbaLinkedSessionJoybusBootstrap::default()
            .with_bootstrap_target(game_boy_player_bootstrap_target(2))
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

    fn game_boy_player_bootstrap_target(console_index: usize) -> HeadlessGbaLinkedSessionJoybusBootstrapTarget {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget::new(console_index).into()
    }
}
