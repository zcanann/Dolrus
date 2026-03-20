use common_errors::DolrusError;
use emulation_arm_core::ArmRegisterFile;

use super::super::super::GbaMachine;
use super::game_pak_test_machine_builder::{build_game_pak_test_machine_with_rom_setup, configure_thumb_execution_mode, skip_bios_load};
use super::{GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS, write_halfwords};
use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;

mod block_transfer_prefetch_test_machines;
mod control_transfer_prefetch_test_machines;
mod non_control_transfer_prefetch_test_machines;

pub(in super::super) use block_transfer_prefetch_test_machines::*;
pub(in super::super) use control_transfer_prefetch_test_machines::*;
pub(in super::super) use non_control_transfer_prefetch_test_machines::*;

pub(super) const BLOCK_TRANSFER_TEST_WORDS: [u32; 8] = [
    0x1111_1111,
    0x2222_2222,
    0x3333_3333,
    0x4444_4444,
    0x5555_5555,
    0x6666_6666,
    0x7777_7777,
    0x8888_8888,
];

fn arm_block_transfer_register_mask(register_count: u8) -> u16 {
    let clamped_register_count = register_count.min(8);
    let mut register_mask = 0u16;

    for register_offset in 0..usize::from(clamped_register_count) {
        let register_number = register_offset + 1;
        register_mask |= 1u16 << register_number;
    }

    register_mask
}

pub(super) fn thumb_block_transfer_register_mask(register_count: u8) -> u8 {
    arm_block_transfer_register_mask(register_count.min(7)) as u8
}

pub(super) fn write_arm_rom_words(
    rom_bytes: &mut [u8],
    start_offset: usize,
    words: &[u32],
) {
    for (word_index, word) in words.iter().enumerate() {
        let byte_offset = start_offset + (word_index * 4);
        rom_bytes[byte_offset..byte_offset + 4].copy_from_slice(&word.to_le_bytes());
    }
}

pub(super) fn seed_thumb_game_pak_prefetch_state(
    mut machine: GbaMachine,
    next_instruction_address: u32,
    prefetched_halfword_count: u8,
) -> GbaMachine {
    machine.arm7tdmi_game_pak_prefetch_state = Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(
        next_instruction_address,
        prefetched_halfword_count,
    ));
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;

    machine
}

pub(super) fn seed_arm_game_pak_prefetch_state(
    mut machine: GbaMachine,
    next_instruction_address: u32,
    prefetched_halfword_count: u8,
) -> GbaMachine {
    machine.arm7tdmi_game_pak_prefetch_state = Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(
        next_instruction_address,
        prefetched_halfword_count,
    ));
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;

    machine
}

pub(super) fn build_game_pak_prefetch_test_machine_with_rom_setup<ConfigureRom, ConfigureBios, ConfigureRegisterFile>(
    waitcnt: u16,
    instruction_address: u32,
    program_counter_prefetch_offset: u32,
    rom_byte_count: usize,
    configure_rom: ConfigureRom,
    configure_bios: ConfigureBios,
    data_writes: &[(u32, u32)],
    register_writes: &[(usize, u32)],
    configure_register_file: ConfigureRegisterFile,
) -> GbaMachine
where
    ConfigureRom: FnOnce(&mut [u8]),
    ConfigureBios: FnOnce(&mut [u8]) -> bool,
    ConfigureRegisterFile: FnOnce(&mut ArmRegisterFile) -> Result<(), DolrusError>,
{
    build_game_pak_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        program_counter_prefetch_offset,
        rom_byte_count,
        |rom_bytes, _memory_writes| configure_rom(rom_bytes),
        configure_bios,
        data_writes,
        register_writes,
        configure_register_file,
    )
}

pub(super) fn build_thumb_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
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

pub(super) fn build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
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
