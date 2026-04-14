use common_errors::DolrusError;
use emulation_gamecube_loader::GameCubeIplLowMemoryWord;

use super::GameCubeMachine;

impl GameCubeMachine {
    pub(crate) fn validate_retained_ipl_bootstrap_state(&self) -> Result<(), DolrusError> {
        let Some(retained_handoff_state) = self.retained_ipl_apploader_handoff_state.as_ref() else {
            return Ok(());
        };

        let retained_boot_header_block = retained_handoff_state.boot_header_block();
        let retained_bi2_block = retained_handoff_state.bi2_block();
        let [
            staged_low_memory_word_0,
            staged_low_memory_word_1,
            staged_low_memory_word_2,
            staged_low_memory_word_3,
            staged_low_memory_word_4,
            staged_low_memory_word_5,
            staged_low_memory_word_6,
            staged_low_memory_word_7,
            staged_low_memory_word_8,
            staged_low_memory_word_9,
            staged_low_memory_word_10,
            staged_low_memory_word_11,
        ] = retained_handoff_state
            .low_memory_words()
            .map(|retained_low_memory_word| {
                self.main_ram
                    .read_u32(retained_low_memory_word.main_ram_address())
                    .map(|word_value| GameCubeIplLowMemoryWord::new(retained_low_memory_word.main_ram_address(), word_value))
            });
        let staged_low_memory_words = [
            staged_low_memory_word_0?,
            staged_low_memory_word_1?,
            staged_low_memory_word_2?,
            staged_low_memory_word_3?,
            staged_low_memory_word_4?,
            staged_low_memory_word_5?,
            staged_low_memory_word_6?,
            staged_low_memory_word_7?,
            staged_low_memory_word_8?,
            staged_low_memory_word_9?,
            staged_low_memory_word_10?,
            staged_low_memory_word_11?,
        ];

        retained_handoff_state.validate_staged_memory_matches_retained_state(
            &self
                .main_ram
                .read_bytes(retained_boot_header_block.main_ram_address(), retained_boot_header_block.bytes().len())?,
            &self
                .main_ram
                .read_bytes(retained_bi2_block.main_ram_address(), retained_bi2_block.bytes().len())?,
            staged_low_memory_words,
        )
    }
}
