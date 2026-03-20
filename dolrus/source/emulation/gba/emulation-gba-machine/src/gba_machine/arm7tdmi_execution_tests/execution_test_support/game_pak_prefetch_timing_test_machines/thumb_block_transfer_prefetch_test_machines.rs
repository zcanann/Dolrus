use super::super::super::super::GbaMachine;
use super::super::game_pak_test_machine_builder::{configure_thumb_execution_mode, skip_bios_load};
use super::super::{
    GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
    write_halfwords,
};
use super::{BLOCK_TRANSFER_TEST_WORDS, build_game_pak_prefetch_test_machine_with_rom_setup, thumb_block_transfer_register_mask};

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
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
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

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
    waitcnt: u16,
    source_setup_offset: usize,
    source_setup_opcodes: &[u16],
    block_transfer_opcodes: &[u16],
    loaded_words: &[u32],
    data_register_index: usize,
    register_words_start_index: usize,
    register_words: &[u32],
) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        source_setup_offset,
        source_setup_opcodes,
        block_transfer_opcodes,
        loaded_words,
        data_register_index,
        register_words_start_index,
        register_words,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    source_setup_offset: usize,
    source_setup_opcodes: &[u16],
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
        instruction_address,
        4,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(rom_bytes, source_setup_offset, source_setup_opcodes);
            write_halfwords(rom_bytes, 0x01FF_FFFC, block_transfer_opcodes);
        },
        skip_bios_load,
        &data_writes,
        &register_writes,
        configure_thumb_execution_mode,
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
        configure_thumb_execution_mode,
    )
}
