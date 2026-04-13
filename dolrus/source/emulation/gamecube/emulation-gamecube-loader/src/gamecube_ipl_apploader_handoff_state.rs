use common_errors::DolrusError;

use crate::{GameCubeIplBootHeaderBlock, GameCubeIplLowMemoryWord};

const GAMECUBE_IPL_LOW_MEMORY_WORD_COUNT: usize = 10;
const GAMECUBE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS: u32 = 0x8000_0020;
const GAMECUBE_BOOTED_FROM_BOOTROM_MAGIC_WORD_VALUE: u32 = 0x0D15_EA5E;
const GAMECUBE_MAIN_RAM_SIZE_WORD_ADDRESS: u32 = 0x8000_0028;
const GAMECUBE_MAIN_RAM_SIZE_WORD_VALUE: u32 = 0x0180_0000;
const GAMECUBE_CONSOLE_TYPE_WORD_ADDRESS: u32 = 0x8000_002C;
const GAMECUBE_LATEST_DEVKIT_CONSOLE_TYPE_WORD_VALUE: u32 = 0x1000_0006;
const GAMECUBE_TV_MODE_WORD_ADDRESS: u32 = 0x8000_00CC;
const GAMECUBE_ARAM_SIZE_WORD_ADDRESS: u32 = 0x8000_00D0;
const GAMECUBE_ARAM_SIZE_WORD_VALUE: u32 = 0x0100_0000;
const GAMECUBE_BUS_CLOCK_WORD_ADDRESS: u32 = 0x8000_00F8;
const GAMECUBE_BUS_CLOCK_WORD_VALUE: u32 = 0x09A7_EC80;
const GAMECUBE_CPU_CLOCK_WORD_ADDRESS: u32 = 0x8000_00FC;
const GAMECUBE_CPU_CLOCK_WORD_VALUE: u32 = 0x1CF7_C580;
const GAMECUBE_DSI_HANDLER_WORD_ADDRESS: u32 = 0x8000_0300;
const GAMECUBE_FPU_HANDLER_WORD_ADDRESS: u32 = 0x8000_0800;
const GAMECUBE_SYSCALL_HANDLER_WORD_ADDRESS: u32 = 0x8000_0C00;
const GAMECUBE_DEFAULT_EXCEPTION_HANDLER_RFI_WORD_VALUE: u32 = 0x4C00_0064;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameCubeIplApploaderHandoffState {
    stack_pointer_register_value: u32,
    small_data_area2_base_register_value: u32,
    small_data_area_base_register_value: u32,
    boot_header_block: GameCubeIplBootHeaderBlock,
    low_memory_words: [GameCubeIplLowMemoryWord; GAMECUBE_IPL_LOW_MEMORY_WORD_COUNT],
}

impl GameCubeIplApploaderHandoffState {
    pub fn from_disc_region_code_and_disc_bytes(
        region_code: char,
        disc_bytes: &[u8],
    ) -> Result<Self, DolrusError> {
        let boot_header_block = GameCubeIplBootHeaderBlock::from_disc_bytes(disc_bytes)?;

        Ok(Self::from_disc_region_code_and_boot_header_block(region_code, boot_header_block))
    }

    pub const fn from_disc_region_code_and_boot_header_block(
        region_code: char,
        boot_header_block: GameCubeIplBootHeaderBlock,
    ) -> Self {
        let is_pal_region = matches!(region_code, 'A' | 'E');
        if matches!(region_code, 'A' | 'E') {
            return Self {
                stack_pointer_register_value: 0x815E_DCA8,
                small_data_area2_base_register_value: 0x814B_5B20,
                small_data_area_base_register_value: 0x814B_4FC0,
                boot_header_block,
                low_memory_words: build_low_memory_words(is_pal_region),
            };
        }

        Self {
            stack_pointer_register_value: 0x8156_6550,
            small_data_area2_base_register_value: 0x8146_5CC0,
            small_data_area_base_register_value: 0x8146_5320,
            boot_header_block,
            low_memory_words: build_low_memory_words(is_pal_region),
        }
    }

    pub const fn stack_pointer_register_value(self) -> u32 {
        self.stack_pointer_register_value
    }

    pub const fn small_data_area2_base_register_value(self) -> u32 {
        self.small_data_area2_base_register_value
    }

    pub const fn small_data_area_base_register_value(self) -> u32 {
        self.small_data_area_base_register_value
    }

    pub const fn boot_header_block(self) -> GameCubeIplBootHeaderBlock {
        self.boot_header_block
    }

    pub const fn low_memory_words(&self) -> &[GameCubeIplLowMemoryWord; GAMECUBE_IPL_LOW_MEMORY_WORD_COUNT] {
        &self.low_memory_words
    }
}

const fn build_low_memory_words(is_pal_region: bool) -> [GameCubeIplLowMemoryWord; GAMECUBE_IPL_LOW_MEMORY_WORD_COUNT] {
    [
        GameCubeIplLowMemoryWord::new(GAMECUBE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS, GAMECUBE_BOOTED_FROM_BOOTROM_MAGIC_WORD_VALUE),
        GameCubeIplLowMemoryWord::new(GAMECUBE_MAIN_RAM_SIZE_WORD_ADDRESS, GAMECUBE_MAIN_RAM_SIZE_WORD_VALUE),
        GameCubeIplLowMemoryWord::new(GAMECUBE_CONSOLE_TYPE_WORD_ADDRESS, GAMECUBE_LATEST_DEVKIT_CONSOLE_TYPE_WORD_VALUE),
        GameCubeIplLowMemoryWord::new(GAMECUBE_TV_MODE_WORD_ADDRESS, if is_pal_region { 1 } else { 0 }),
        GameCubeIplLowMemoryWord::new(GAMECUBE_ARAM_SIZE_WORD_ADDRESS, GAMECUBE_ARAM_SIZE_WORD_VALUE),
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
    use crate::GameCubeIplBootHeaderBlock;

    #[test]
    fn uses_pal_bs2_register_seed_values_for_pal_region_codes() {
        let handoff_state =
            GameCubeIplApploaderHandoffState::from_disc_region_code_and_boot_header_block('E', GameCubeIplBootHeaderBlock::new(build_boot_header_bytes()));

        assert_eq!(handoff_state.stack_pointer_register_value(), 0x815E_DCA8);
        assert_eq!(handoff_state.small_data_area2_base_register_value(), 0x814B_5B20);
        assert_eq!(handoff_state.small_data_area_base_register_value(), 0x814B_4FC0);
        assert_eq!(handoff_state.boot_header_block().main_ram_address(), 0x8000_0000);
        assert_eq!(handoff_state.boot_header_block().bytes(), &build_boot_header_bytes());
        assert_eq!(
            handoff_state.low_memory_words(),
            &[
                crate::GameCubeIplLowMemoryWord::new(0x8000_0020, 0x0D15_EA5E),
                crate::GameCubeIplLowMemoryWord::new(0x8000_0028, 0x0180_0000),
                crate::GameCubeIplLowMemoryWord::new(0x8000_002C, 0x1000_0006),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00CC, 1),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00D0, 0x0100_0000),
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
        let handoff_state =
            GameCubeIplApploaderHandoffState::from_disc_region_code_and_boot_header_block('J', GameCubeIplBootHeaderBlock::new(build_boot_header_bytes()));

        assert_eq!(handoff_state.stack_pointer_register_value(), 0x8156_6550);
        assert_eq!(handoff_state.small_data_area2_base_register_value(), 0x8146_5CC0);
        assert_eq!(handoff_state.small_data_area_base_register_value(), 0x8146_5320);
        assert_eq!(handoff_state.low_memory_words()[3], crate::GameCubeIplLowMemoryWord::new(0x8000_00CC, 0));
    }

    #[test]
    fn copies_the_boot_header_block_from_disc_bytes() {
        let boot_header_bytes = build_boot_header_bytes();

        let handoff_state = GameCubeIplApploaderHandoffState::from_disc_region_code_and_disc_bytes('E', &boot_header_bytes).unwrap();

        assert_eq!(handoff_state.boot_header_block().bytes(), &boot_header_bytes);
    }

    fn build_boot_header_bytes() -> [u8; 0x20] {
        [
            b'G', b'Z', b'L', b'E', b'0', b'1', 1, 2, 1, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xC2, 0x33, 0x9F, 0x3D,
        ]
    }
}
