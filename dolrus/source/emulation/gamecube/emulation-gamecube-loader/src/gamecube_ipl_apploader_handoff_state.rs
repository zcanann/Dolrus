use common_errors::DolrusError;

use crate::{GameCubeIplBi2Block, GameCubeIplBootHeaderBlock, GameCubeIplLowMemoryWord};

const GAMECUBE_IPL_LOW_MEMORY_WORD_COUNT: usize = 12;
const GAMECUBE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS: u32 = 0x8000_0020;
const GAMECUBE_BOOTED_FROM_BOOTROM_MAGIC_WORD_VALUE: u32 = 0x0D15_EA5E;
const GAMECUBE_MAIN_RAM_SIZE_WORD_ADDRESS: u32 = 0x8000_0028;
const GAMECUBE_MAIN_RAM_SIZE_WORD_VALUE: u32 = 0x0180_0000;
const GAMECUBE_CONSOLE_TYPE_WORD_ADDRESS: u32 = 0x8000_002C;
const GAMECUBE_LATEST_DEVKIT_CONSOLE_TYPE_WORD_VALUE: u32 = 0x1000_0006;
const GAMECUBE_TV_MODE_WORD_ADDRESS: u32 = 0x8000_00CC;
const GAMECUBE_ARAM_SIZE_WORD_ADDRESS: u32 = 0x8000_00D0;
const GAMECUBE_ARAM_SIZE_WORD_VALUE: u32 = 0x0100_0000;
const GAMECUBE_SIMULATED_MAIN_RAM_SIZE_WORD_ADDRESS: u32 = 0x8000_00F0;
const GAMECUBE_BI2_LOCATION_WORD_ADDRESS: u32 = 0x8000_00F4;
const GAMECUBE_BUS_CLOCK_WORD_ADDRESS: u32 = 0x8000_00F8;
const GAMECUBE_BUS_CLOCK_WORD_VALUE: u32 = 0x09A7_EC80;
const GAMECUBE_CPU_CLOCK_WORD_ADDRESS: u32 = 0x8000_00FC;
const GAMECUBE_CPU_CLOCK_WORD_VALUE: u32 = 0x1CF7_C580;
const GAMECUBE_DSI_HANDLER_WORD_ADDRESS: u32 = 0x8000_0300;
const GAMECUBE_FPU_HANDLER_WORD_ADDRESS: u32 = 0x8000_0800;
const GAMECUBE_SYSCALL_HANDLER_WORD_ADDRESS: u32 = 0x8000_0C00;
const GAMECUBE_DEFAULT_EXCEPTION_HANDLER_RFI_WORD_VALUE: u32 = 0x4C00_0064;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameCubeIplApploaderHandoffState {
    stack_pointer_register_value: u32,
    small_data_area2_base_register_value: u32,
    small_data_area_base_register_value: u32,
    boot_header_block: GameCubeIplBootHeaderBlock,
    bi2_block: GameCubeIplBi2Block,
    low_memory_words: [GameCubeIplLowMemoryWord; GAMECUBE_IPL_LOW_MEMORY_WORD_COUNT],
}

impl GameCubeIplApploaderHandoffState {
    pub fn from_disc_region_code_and_disc_bytes(
        region_code: char,
        disc_bytes: &[u8],
    ) -> Result<Self, DolrusError> {
        let boot_header_block = GameCubeIplBootHeaderBlock::from_disc_bytes(disc_bytes)?;
        let bi2_block = GameCubeIplBi2Block::from_disc_bytes(disc_bytes)?;

        Ok(Self::from_disc_region_code_and_blocks(region_code, boot_header_block, bi2_block))
    }

    pub fn from_disc_region_code_and_blocks(
        region_code: char,
        boot_header_block: GameCubeIplBootHeaderBlock,
        bi2_block: GameCubeIplBi2Block,
    ) -> Self {
        let is_pal_region = matches!(region_code, 'A' | 'E');
        if matches!(region_code, 'A' | 'E') {
            return Self {
                stack_pointer_register_value: 0x815E_DCA8,
                small_data_area2_base_register_value: 0x814B_5B20,
                small_data_area_base_register_value: 0x814B_4FC0,
                boot_header_block,
                bi2_block: bi2_block.clone(),
                low_memory_words: build_low_memory_words(is_pal_region, &bi2_block),
            };
        }

        Self {
            stack_pointer_register_value: 0x8156_6550,
            small_data_area2_base_register_value: 0x8146_5CC0,
            small_data_area_base_register_value: 0x8146_5320,
            boot_header_block,
            bi2_block: bi2_block.clone(),
            low_memory_words: build_low_memory_words(is_pal_region, &bi2_block),
        }
    }

    pub const fn stack_pointer_register_value(&self) -> u32 {
        self.stack_pointer_register_value
    }

    pub const fn small_data_area2_base_register_value(&self) -> u32 {
        self.small_data_area2_base_register_value
    }

    pub const fn small_data_area_base_register_value(&self) -> u32 {
        self.small_data_area_base_register_value
    }

    pub const fn boot_header_block(&self) -> GameCubeIplBootHeaderBlock {
        self.boot_header_block
    }

    pub const fn bi2_block(&self) -> &GameCubeIplBi2Block {
        &self.bi2_block
    }

    pub const fn low_memory_words(&self) -> &[GameCubeIplLowMemoryWord; GAMECUBE_IPL_LOW_MEMORY_WORD_COUNT] {
        &self.low_memory_words
    }

    pub fn validate_staged_memory_matches_retained_state(
        &self,
        staged_boot_header_bytes: &[u8],
        staged_bi2_bytes: &[u8],
        staged_low_memory_words: [GameCubeIplLowMemoryWord; GAMECUBE_IPL_LOW_MEMORY_WORD_COUNT],
    ) -> Result<(), DolrusError> {
        GameCubeIplBootHeaderBlock::from_staged_bytes(staged_boot_header_bytes)?.validate_matches_retained_state(self.boot_header_block())?;
        GameCubeIplBi2Block::from_staged_bytes(staged_bi2_bytes)?.validate_matches_retained_state(self.bi2_block.clone())?;

        for (staged_low_memory_word, retained_low_memory_word) in staged_low_memory_words
            .into_iter()
            .zip(self.low_memory_words.iter().copied())
        {
            staged_low_memory_word.validate_matches_retained_state(retained_low_memory_word)?;
        }

        Ok(())
    }
}

fn build_low_memory_words(
    is_pal_region: bool,
    bi2_block: &GameCubeIplBi2Block,
) -> [GameCubeIplLowMemoryWord; GAMECUBE_IPL_LOW_MEMORY_WORD_COUNT] {
    [
        GameCubeIplLowMemoryWord::new(GAMECUBE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS, GAMECUBE_BOOTED_FROM_BOOTROM_MAGIC_WORD_VALUE),
        GameCubeIplLowMemoryWord::new(GAMECUBE_MAIN_RAM_SIZE_WORD_ADDRESS, GAMECUBE_MAIN_RAM_SIZE_WORD_VALUE),
        GameCubeIplLowMemoryWord::new(GAMECUBE_CONSOLE_TYPE_WORD_ADDRESS, GAMECUBE_LATEST_DEVKIT_CONSOLE_TYPE_WORD_VALUE),
        GameCubeIplLowMemoryWord::new(GAMECUBE_TV_MODE_WORD_ADDRESS, if is_pal_region { 1 } else { 0 }),
        GameCubeIplLowMemoryWord::new(GAMECUBE_ARAM_SIZE_WORD_ADDRESS, GAMECUBE_ARAM_SIZE_WORD_VALUE),
        GameCubeIplLowMemoryWord::new(GAMECUBE_SIMULATED_MAIN_RAM_SIZE_WORD_ADDRESS, bi2_block.simulated_memory_size_bytes()),
        GameCubeIplLowMemoryWord::new(GAMECUBE_BI2_LOCATION_WORD_ADDRESS, bi2_block.main_ram_address()),
        GameCubeIplLowMemoryWord::new(GAMECUBE_BUS_CLOCK_WORD_ADDRESS, GAMECUBE_BUS_CLOCK_WORD_VALUE),
        GameCubeIplLowMemoryWord::new(GAMECUBE_CPU_CLOCK_WORD_ADDRESS, GAMECUBE_CPU_CLOCK_WORD_VALUE),
        GameCubeIplLowMemoryWord::new(GAMECUBE_DSI_HANDLER_WORD_ADDRESS, GAMECUBE_DEFAULT_EXCEPTION_HANDLER_RFI_WORD_VALUE),
        GameCubeIplLowMemoryWord::new(GAMECUBE_FPU_HANDLER_WORD_ADDRESS, GAMECUBE_DEFAULT_EXCEPTION_HANDLER_RFI_WORD_VALUE),
        GameCubeIplLowMemoryWord::new(GAMECUBE_SYSCALL_HANDLER_WORD_ADDRESS, GAMECUBE_DEFAULT_EXCEPTION_HANDLER_RFI_WORD_VALUE),
    ]
}

#[cfg(test)]
mod tests {
    use super::GameCubeIplApploaderHandoffState;
    use crate::{GameCubeIplBi2Block, GameCubeIplBootHeaderBlock};

    #[test]
    fn uses_pal_bs2_register_seed_values_for_pal_region_codes() {
        let handoff_state = GameCubeIplApploaderHandoffState::from_disc_region_code_and_blocks(
            'E',
            GameCubeIplBootHeaderBlock::new(build_boot_header_bytes()),
            GameCubeIplBi2Block::new(build_bi2_bytes()),
        );

        assert_eq!(handoff_state.stack_pointer_register_value(), 0x815E_DCA8);
        assert_eq!(handoff_state.small_data_area2_base_register_value(), 0x814B_5B20);
        assert_eq!(handoff_state.small_data_area_base_register_value(), 0x814B_4FC0);
        assert_eq!(handoff_state.boot_header_block().main_ram_address(), 0x8000_0000);
        assert_eq!(handoff_state.boot_header_block().bytes(), &build_boot_header_bytes());
        assert_eq!(handoff_state.bi2_block().main_ram_address(), 0x817F_DF80);
        assert_eq!(handoff_state.bi2_block().simulated_memory_size_bytes(), 0x0180_0000);
        assert_eq!(handoff_state.bi2_block().bytes(), &build_bi2_bytes());
        assert_eq!(
            handoff_state.low_memory_words(),
            &[
                crate::GameCubeIplLowMemoryWord::new(0x8000_0020, 0x0D15_EA5E),
                crate::GameCubeIplLowMemoryWord::new(0x8000_0028, 0x0180_0000),
                crate::GameCubeIplLowMemoryWord::new(0x8000_002C, 0x1000_0006),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00CC, 1),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00D0, 0x0100_0000),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00F0, 0x0180_0000),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00F4, 0x817F_DF80),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00F8, 0x09A7_EC80),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00FC, 0x1CF7_C580),
                crate::GameCubeIplLowMemoryWord::new(0x8000_0300, 0x4C00_0064),
                crate::GameCubeIplLowMemoryWord::new(0x8000_0800, 0x4C00_0064),
                crate::GameCubeIplLowMemoryWord::new(0x8000_0C00, 0x4C00_0064),
            ]
        );
    }

    #[test]
    fn uses_ntsc_bs2_register_seed_values_for_non_pal_region_codes() {
        let handoff_state = GameCubeIplApploaderHandoffState::from_disc_region_code_and_blocks(
            'J',
            GameCubeIplBootHeaderBlock::new(build_boot_header_bytes()),
            GameCubeIplBi2Block::new(build_bi2_bytes()),
        );

        assert_eq!(handoff_state.stack_pointer_register_value(), 0x8156_6550);
        assert_eq!(handoff_state.small_data_area2_base_register_value(), 0x8146_5CC0);
        assert_eq!(handoff_state.small_data_area_base_register_value(), 0x8146_5320);
        assert_eq!(handoff_state.low_memory_words()[3], crate::GameCubeIplLowMemoryWord::new(0x8000_00CC, 0));
    }

    #[test]
    fn copies_the_boot_header_block_from_disc_bytes() {
        let mut disc_bytes = vec![0u8; 0x2440];
        disc_bytes[..0x20].copy_from_slice(&build_boot_header_bytes());
        disc_bytes[0x440..0x2440].copy_from_slice(&build_bi2_bytes());

        let handoff_state = GameCubeIplApploaderHandoffState::from_disc_region_code_and_disc_bytes('E', &disc_bytes).unwrap();

        assert_eq!(handoff_state.boot_header_block().bytes(), &build_boot_header_bytes());
        assert_eq!(handoff_state.bi2_block().bytes(), &build_bi2_bytes());
    }

    #[test]
    fn validates_matching_staged_memory_views_against_the_retained_handoff_state() {
        let handoff_state = GameCubeIplApploaderHandoffState::from_disc_region_code_and_blocks(
            'E',
            GameCubeIplBootHeaderBlock::new(build_boot_header_bytes()),
            GameCubeIplBi2Block::new(build_bi2_bytes()),
        );

        handoff_state
            .validate_staged_memory_matches_retained_state(&build_boot_header_bytes(), &build_bi2_bytes(), *handoff_state.low_memory_words())
            .unwrap();
    }

    #[test]
    fn rejects_boot_header_drift_in_staged_memory_views() {
        let handoff_state = GameCubeIplApploaderHandoffState::from_disc_region_code_and_blocks(
            'E',
            GameCubeIplBootHeaderBlock::new(build_boot_header_bytes()),
            GameCubeIplBi2Block::new(build_bi2_bytes()),
        );
        let mut drifted_boot_header_bytes = build_boot_header_bytes();
        drifted_boot_header_bytes[0] = b'R';

        let validation_error = handoff_state
            .validate_staged_memory_matches_retained_state(&drifted_boot_header_bytes, &build_bi2_bytes(), *handoff_state.low_memory_words())
            .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gamecube machine retained IPL boot header byte at 0x80000000 has 0x52 but the retained typed handoff expects 0x47"
        );
    }

    #[test]
    fn rejects_low_memory_word_drift_in_staged_memory_views() {
        let handoff_state = GameCubeIplApploaderHandoffState::from_disc_region_code_and_blocks(
            'E',
            GameCubeIplBootHeaderBlock::new(build_boot_header_bytes()),
            GameCubeIplBi2Block::new(build_bi2_bytes()),
        );
        let mut drifted_low_memory_words = *handoff_state.low_memory_words();
        drifted_low_memory_words[6] = crate::GameCubeIplLowMemoryWord::new(0x8000_00F4, 0x817F_DF00);

        let validation_error = handoff_state
            .validate_staged_memory_matches_retained_state(&build_boot_header_bytes(), &build_bi2_bytes(), drifted_low_memory_words)
            .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "gamecube machine retained IPL BI2 location word at 0x800000F4 has 0x817FDF00 instead of 0x817FDF80"
        );
    }

    fn build_boot_header_bytes() -> [u8; 0x20] {
        [
            b'G', b'Z', b'L', b'E', b'0', b'1', 1, 2, 1, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xC2, 0x33, 0x9F, 0x3D,
        ]
    }

    fn build_bi2_bytes() -> [u8; 0x2000] {
        let mut bi2_bytes = [0u8; 0x2000];
        let mut bi2_byte_index = 0usize;
        while bi2_byte_index < 0x2000 {
            bi2_bytes[bi2_byte_index] = (bi2_byte_index % u8::MAX as usize) as u8;
            bi2_byte_index += 1;
        }
        bi2_bytes[0x04..0x08].copy_from_slice(&0x0180_0000u32.to_be_bytes());
        bi2_bytes
    }
}
