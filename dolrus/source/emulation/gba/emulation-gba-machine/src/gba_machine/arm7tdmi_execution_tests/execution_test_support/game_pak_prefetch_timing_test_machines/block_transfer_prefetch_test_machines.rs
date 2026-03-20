use common_errors::DolrusError;
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmPrivilegeMode, ArmRegisterFile};

use super::super::super::super::GbaMachine;
use super::super::game_pak_test_machine_builder::{no_register_file_setup, skip_bios_load};
use super::super::{
    GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GamePakPrefetchTargetOpcode, write_game_pak_prefetch_target_opcode,
    write_halfwords,
};
use super::{
    BLOCK_TRANSFER_TEST_WORDS, build_game_pak_prefetch_test_machine_with_rom_setup, build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine, thumb_block_transfer_register_mask, write_arm_rom_words,
};

pub(crate) fn build_thumb_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        0x0000,
        &[0x2303, 0x2404, 0x2505, 0x2606],
        &[0xC000, 0x2202],
        &[],
        0,
        0,
        &[],
    )
}

pub(crate) fn build_thumb_game_pak_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_same_bank_block_transfer_prefetch_test_machine(waitcnt, &[0xC000, 0x2202, 0x2303, 0x2404, 0x2505, 0x2606], &[], 0, 0, &[])
}

pub(crate) fn build_thumb_game_pak_rom1_to_rom2_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0000,
        &[0x2303, 0x2404, 0x2505, 0x2606],
        &[0xC000, 0x2202],
        &[],
        0,
        0,
        &[],
    )
}

pub(crate) fn build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        super::super::GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0020,
        &[0x2105],
        &[0xC800],
        &[0x0A00_0021],
        0,
        0,
        &[],
    )
}

pub(crate) fn build_thumb_game_pak_rom1_to_rom2_empty_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0020,
        &[0x2105],
        &[0xC800],
        &[0x0C00_0021],
        0,
        0,
        &[],
    )
}

pub(crate) fn build_thumb_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_thumb_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        0x0000,
        &[0x2202, 0x2303, 0x2404, 0x2505],
        &[
            u16::from(0xC000u16 | u16::from(thumb_block_transfer_register_mask(register_count))),
            0x2101,
        ],
        &[],
        0,
        1,
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
    )
}

pub(crate) fn build_thumb_game_pak_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_thumb_game_pak_same_bank_block_transfer_prefetch_test_machine(
        waitcnt,
        &[
            u16::from(0xC000u16 | u16::from(thumb_block_transfer_register_mask(register_count))),
            0x2101,
            0x2202,
            0x2303,
            0x2404,
            0x2505,
        ],
        &[],
        0,
        1,
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
    )
}

pub(crate) fn build_thumb_game_pak_rom1_to_rom2_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0000,
        &[0x2202, 0x2303, 0x2404, 0x2505],
        &[
            u16::from(0xC000u16 | u16::from(thumb_block_transfer_register_mask(register_count))),
            0x2101,
        ],
        &[],
        0,
        1,
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
    )
}

pub(crate) fn build_thumb_game_pak_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_thumb_game_pak_same_bank_block_transfer_prefetch_test_machine(
        waitcnt,
        &[
            u16::from(0xC800u16 | u16::from(thumb_block_transfer_register_mask(register_count))),
            0x46C0,
            0x46C0,
            0x46C0,
            0x46C0,
            0x46C0,
        ],
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
        0,
        0,
        &[],
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        &[0xE3A0_2002, 0xE3A0_3003, 0xE3A0_4004],
        0xE8A0_0000,
        &[0xE3A0_1001],
        None,
        &[],
        &[],
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_2002, 0xE3A0_3003, 0xE3A0_4004],
        0xE8A0_0000,
        &[0xE3A0_1001],
        None,
        &[],
        &[],
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        &[],
        0xE8B0_0000,
        &[],
        Some(GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003)),
        &[0x0A00_0020],
        &[],
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_empty_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        &[],
        0xE8B0_0000,
        &[],
        Some(GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003)),
        &[0x0C00_0020],
        &[],
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(8));

    build_arm_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        &[0xE3A0_2002, 0xE3A0_3003, 0xE3A0_4004, 0xE3A0_5005],
        0xE8A0_0000u32 | u32::from(super::arm_block_transfer_register_mask(register_count)),
        &[0xE3A0_1001],
        None,
        &[],
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
    )
}

pub(crate) fn build_arm_game_pak_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_same_bank_block_transfer_prefetch_test_machine(
        waitcnt,
        0xE8A0_0000,
        &[0xE3A0_1001, 0xE3A0_2002, 0xE3A0_3003, 0xE3A0_4004],
        &[],
        &[(0, 0x0300_0100)],
        no_register_file_setup,
    )
}

pub(crate) fn build_arm_game_pak_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(8));

    build_arm_game_pak_same_bank_block_transfer_prefetch_test_machine(
        waitcnt,
        0xE8A0_0000u32 | u32::from(super::arm_block_transfer_register_mask(register_count)),
        &[0xE3A0_1001, 0xE3A0_2002, 0xE3A0_3003, 0xE3A0_4004, 0xE3A0_5005],
        &[],
        &[
            (0, 0x0300_0100),
            (1, 0x1111_1111),
            (2, 0x2222_2222),
            (3, 0x3333_3333),
            (4, 0x4444_4444),
            (5, 0x5555_5555),
            (6, BLOCK_TRANSFER_TEST_WORDS[clamped_register_count - 2]),
            (7, BLOCK_TRANSFER_TEST_WORDS[clamped_register_count - 1]),
        ],
        no_register_file_setup,
    )
}

pub(crate) fn build_arm_game_pak_special_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_same_bank_block_transfer_prefetch_test_machine(
        waitcnt,
        ARM_SPECIAL_STORE_MULTIPLE_OPCODE,
        &[0xE3A0_1001, 0xE3A0_2002],
        &[],
        &[
            (0, 0x0300_0100),
            (1, 0x1111_1111),
            (2, 0x2222_2222),
            (3, 0x3333_3333),
            (4, 0x4444_4444),
            (5, 0x5555_5555),
        ],
        |register_file| configure_arm_special_block_transfer_register_file(register_file, 0x6666_6666, 0x7777_7777),
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_special_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_special_store_multiple_rom_boundary_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(8));

    build_arm_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_2002, 0xE3A0_3003, 0xE3A0_4004, 0xE3A0_5005],
        0xE8A0_0000u32 | u32::from(super::arm_block_transfer_register_mask(register_count)),
        &[0xE3A0_1001],
        None,
        &[],
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_special_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_special_store_multiple_rom_boundary_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_arm_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        &[0xE3A0_9009, 0xE3A0_A00A, 0xE3A0_B00B, 0xE3A0_C00C],
        0xE8B0_0000u32 | u32::from(super::arm_block_transfer_register_mask(register_count.min(7))),
        &[0xE3A0_8008],
        None,
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
        &[],
    )
}

pub(crate) fn build_arm_game_pak_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_arm_game_pak_same_bank_block_transfer_prefetch_test_machine(
        waitcnt,
        0xE8B0_0000u32 | u32::from(super::arm_block_transfer_register_mask(register_count.min(7))),
        &[0xE3A0_8008, 0xE3A0_9009, 0xE3A0_A00A, 0xE3A0_B00B, 0xE3A0_C00C],
        &[
            (0x0300_0100, 0x1111_1111),
            (0x0300_0104, 0x2222_2222),
            (0x0300_0108, 0x3333_3333),
            (0x0300_010C, 0x4444_4444),
            (0x0300_0110, 0x5555_5555),
            (0x0300_0114, 0x6666_6666),
            (0x0300_0118, BLOCK_TRANSFER_TEST_WORDS[clamped_register_count - 1]),
        ],
        &[(0, 0x0300_0100)],
        no_register_file_setup,
    )
}

pub(crate) fn build_arm_game_pak_special_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_same_bank_block_transfer_prefetch_test_machine(
        waitcnt,
        ARM_SPECIAL_LOAD_MULTIPLE_OPCODE,
        &[0xE3A0_8008, 0xE3A0_9009],
        &[
            (0x0300_0100, 0x1111_1111),
            (0x0300_0104, 0x2222_2222),
            (0x0300_0108, 0x3333_3333),
            (0x0300_010C, 0x4444_4444),
            (0x0300_0110, 0x5555_5555),
            (0x0300_0114, 0x6666_6666),
            (0x0300_0118, 0x7777_7777),
        ],
        &[(0, 0x0300_0100)],
        |register_file| configure_arm_special_block_transfer_register_file(register_file, 0xCCCC_CCCD, 0xDDDD_DDDE),
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_special_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_special_load_multiple_rom_boundary_prefetch_test_machine(waitcnt, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS)
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_arm_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_9009, 0xE3A0_A00A, 0xE3A0_B00B, 0xE3A0_C00C],
        0xE8B0_0000u32 | u32::from(super::arm_block_transfer_register_mask(register_count.min(7))),
        &[0xE3A0_8008],
        None,
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
        &[],
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_special_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_special_load_multiple_rom_boundary_prefetch_test_machine(waitcnt, GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS)
}

const ARM_SPECIAL_STORE_MULTIPLE_SOURCE_SETUP_OPCODES: [u32; 4] = [0xE3A0_2002, 0xE3A0_3003, 0xE3A0_4004, 0xE3A0_5005];
const ARM_SPECIAL_LOAD_MULTIPLE_SOURCE_SETUP_OPCODES: [u32; 4] = [0xE3A0_9009, 0xE3A0_A00A, 0xE3A0_B00B, 0xE3A0_C00C];
const ARM_SPECIAL_STORE_MULTIPLE_OPCODE: u32 = 0xE8E0_603E;
const ARM_SPECIAL_LOAD_MULTIPLE_OPCODE: u32 = 0xE8F0_7F00;
const SUPERVISOR_STACK_POINTER: u32 = 0xAAAA_AAAD;
const SUPERVISOR_LINK_REGISTER: u32 = 0xBBBB_BBBE;

fn build_arm_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
    waitcnt: u16,
    source_setup_opcodes: &[u32],
    block_transfer_opcode: u32,
    fallthrough_opcodes: &[u32],
    target_opcode: Option<GamePakPrefetchTargetOpcode>,
    loaded_words: &[u32],
    register_words: &[u32],
) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        source_setup_opcodes,
        block_transfer_opcode,
        fallthrough_opcodes,
        target_opcode,
        loaded_words,
        register_words,
    )
}

fn build_arm_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    source_setup_opcodes: &[u32],
    block_transfer_opcode: u32,
    fallthrough_opcodes: &[u32],
    target_opcode: Option<GamePakPrefetchTargetOpcode>,
    loaded_words: &[u32],
    register_words: &[u32],
) -> GbaMachine {
    let data_address = 0x0300_0100;
    let mut data_writes = Vec::with_capacity(loaded_words.len());
    for (word_index, word) in loaded_words.iter().enumerate() {
        data_writes.push((data_address + ((word_index as u32) * 4), *word));
    }

    let mut register_writes = Vec::with_capacity(register_words.len() + 1);
    register_writes.push((0, data_address));
    for (register_offset, register_word) in register_words.iter().enumerate() {
        register_writes.push((register_offset + 1, *register_word));
    }

    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        8,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_arm_rom_words(rom_bytes, 0x0000, source_setup_opcodes);
            if let Some(target_opcode) = target_opcode {
                write_game_pak_prefetch_target_opcode(rom_bytes, target_opcode);
            }
            rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&block_transfer_opcode.to_le_bytes());
            write_arm_rom_words(rom_bytes, 0x01FF_FFFC, fallthrough_opcodes);
        },
        skip_bios_load,
        &data_writes,
        &register_writes,
        no_register_file_setup,
    )
}

fn build_arm_game_pak_special_store_multiple_rom_boundary_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
) -> GbaMachine {
    build_arm_game_pak_special_block_transfer_rom_boundary_prefetch_test_machine(
        waitcnt,
        instruction_address,
        &ARM_SPECIAL_STORE_MULTIPLE_SOURCE_SETUP_OPCODES,
        ARM_SPECIAL_STORE_MULTIPLE_OPCODE,
        &[0xE3A0_1001],
        &[],
        &[
            (0, 0x0300_0100),
            (1, 0x1111_1111),
            (2, 0x2222_2222),
            (3, 0x3333_3333),
            (4, 0x4444_4444),
            (5, 0x5555_5555),
        ],
        |register_file| configure_arm_special_block_transfer_register_file(register_file, 0x6666_6666, 0x7777_7777),
    )
}

fn build_arm_game_pak_same_bank_block_transfer_prefetch_test_machine<ConfigureRegisterFile>(
    waitcnt: u16,
    block_transfer_opcode: u32,
    fallthrough_opcodes: &[u32],
    data_writes: &[(u32, u32)],
    register_writes: &[(usize, u32)],
    configure_register_file: ConfigureRegisterFile,
) -> GbaMachine
where
    ConfigureRegisterFile: FnOnce(&mut ArmRegisterFile) -> Result<(), DolrusError>,
{
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        8,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_arm_rom_words(rom_bytes, 0x0000, &[block_transfer_opcode]);
            write_arm_rom_words(rom_bytes, 0x0004, fallthrough_opcodes);
        },
        skip_bios_load,
        data_writes,
        register_writes,
        configure_register_file,
    )
}

fn build_arm_game_pak_special_load_multiple_rom_boundary_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
) -> GbaMachine {
    build_arm_game_pak_special_block_transfer_rom_boundary_prefetch_test_machine(
        waitcnt,
        instruction_address,
        &ARM_SPECIAL_LOAD_MULTIPLE_SOURCE_SETUP_OPCODES,
        ARM_SPECIAL_LOAD_MULTIPLE_OPCODE,
        &[0xE3A0_8008],
        &[
            (0x0300_0100, 0x1111_1111),
            (0x0300_0104, 0x2222_2222),
            (0x0300_0108, 0x3333_3333),
            (0x0300_010C, 0x4444_4444),
            (0x0300_0110, 0x5555_5555),
            (0x0300_0114, 0x6666_6666),
            (0x0300_0118, 0x7777_7777),
        ],
        &[(0, 0x0300_0100)],
        |register_file| configure_arm_special_block_transfer_register_file(register_file, 0xCCCC_CCCD, 0xDDDD_DDDE),
    )
}

fn build_thumb_game_pak_same_bank_block_transfer_prefetch_test_machine(
    waitcnt: u16,
    block_transfer_opcodes: &[u16],
    loaded_words: &[u32],
    data_register_index: usize,
    register_words_start_index: usize,
    register_words: &[u32],
) -> GbaMachine {
    let data_address = 0x0300_0100;
    let mut data_writes = Vec::with_capacity(loaded_words.len());
    for (word_index, word) in loaded_words.iter().enumerate() {
        data_writes.push((data_address + ((word_index as u32) * 4), *word));
    }

    let mut register_writes = Vec::with_capacity(register_words.len() + 1);
    register_writes.push((data_register_index, data_address));
    for (register_offset, register_word) in register_words.iter().enumerate() {
        register_writes.push((register_words_start_index + register_offset, *register_word));
    }

    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        4,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| write_halfwords(rom_bytes, 0x0000, block_transfer_opcodes),
        skip_bios_load,
        &data_writes,
        &register_writes,
        super::super::game_pak_test_machine_builder::configure_thumb_execution_mode,
    )
}

fn build_arm_game_pak_special_block_transfer_rom_boundary_prefetch_test_machine<ConfigureRegisterFile>(
    waitcnt: u16,
    instruction_address: u32,
    source_setup_opcodes: &[u32],
    block_transfer_opcode: u32,
    fallthrough_opcodes: &[u32],
    data_writes: &[(u32, u32)],
    register_writes: &[(usize, u32)],
    configure_register_file: ConfigureRegisterFile,
) -> GbaMachine
where
    ConfigureRegisterFile: FnOnce(&mut ArmRegisterFile) -> Result<(), DolrusError>,
{
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        8,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_arm_rom_words(rom_bytes, 0x0000, source_setup_opcodes);
            rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&block_transfer_opcode.to_le_bytes());
            write_arm_rom_words(rom_bytes, 0x01FF_FFFC, fallthrough_opcodes);
        },
        skip_bios_load,
        data_writes,
        register_writes,
        configure_register_file,
    )
}

fn configure_arm_special_block_transfer_register_file(
    register_file: &mut ArmRegisterFile,
    system_stack_pointer: u32,
    system_link_register: u32,
) -> Result<(), DolrusError> {
    register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
    register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, SUPERVISOR_STACK_POINTER)?;
    register_file.write_register(ARM_LINK_REGISTER_INDEX, SUPERVISOR_LINK_REGISTER)?;
    register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
    register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, system_stack_pointer)?;
    register_file.write_register(ARM_LINK_REGISTER_INDEX, system_link_register)?;
    register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)
}
