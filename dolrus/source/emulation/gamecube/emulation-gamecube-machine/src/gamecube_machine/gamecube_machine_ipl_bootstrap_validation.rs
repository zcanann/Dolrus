use common_errors::DolrusError;
use emulation_gamecube_loader::{GameCubeIplBi2Block, GameCubeIplBootHeaderBlock, GameCubeIplLowMemoryWord};

use super::GameCubeMachine;

impl GameCubeMachine {
    pub(crate) fn validate_retained_ipl_bootstrap_state(&self) -> Result<(), DolrusError> {
        let Some(retained_handoff_state) = self.retained_ipl_apploader_handoff_state.as_ref() else {
            return Ok(());
        };

        let retained_boot_header_block = retained_handoff_state.boot_header_block();
        GameCubeIplBootHeaderBlock::from_staged_bytes(
            self.main_ram
                .read_bytes(retained_boot_header_block.main_ram_address(), retained_boot_header_block.bytes().len())?,
        )?
        .validate_matches_retained_state(retained_boot_header_block)?;

        let retained_bi2_block = retained_handoff_state.bi2_block().clone();
        GameCubeIplBi2Block::from_staged_bytes(
            self.main_ram
                .read_bytes(retained_bi2_block.main_ram_address(), retained_bi2_block.bytes().len())?,
        )?
        .validate_matches_retained_state(retained_bi2_block)?;

        for retained_low_memory_word in retained_handoff_state.low_memory_words().iter().copied() {
            GameCubeIplLowMemoryWord::new(
                retained_low_memory_word.main_ram_address(),
                self.main_ram
                    .read_u32(retained_low_memory_word.main_ram_address())?,
            )
            .validate_matches_retained_state(retained_low_memory_word)?;
        }

        Ok(())
    }
}
