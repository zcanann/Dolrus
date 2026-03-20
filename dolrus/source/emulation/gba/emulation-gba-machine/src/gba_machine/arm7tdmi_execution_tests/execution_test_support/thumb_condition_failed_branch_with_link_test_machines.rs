use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::{
    GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE,
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GamePakPrefetchTargetOpcode, THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE,
    build_test_cartridge_rom, write_game_pak_prefetch_target_opcode, write_waitcnt, write_word,
};

const CONDITION_FAILED_BRANCH_OPCODE_BITS: u16 = 0xD10D;
const BRANCH_WITH_LINK_PREFIX_OPCODE_BITS: u16 = 0xF000;
const SAME_BANK_BRANCH_WITH_LINK_SUFFIX_OPCODE_BITS: u16 = 0xF80C;
const ROM_BOUNDARY_BRANCH_WITH_LINK_SUFFIX_OPCODE_BITS: u16 = 0xF80F;
const INITIAL_LINK_REGISTER_VALUE: u32 = 0x1234_5678;

pub(in super::super) fn build_thumb_game_pak_condition_failed_branch_with_link_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_condition_failed_branch_with_link_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        SAME_BANK_BRANCH_WITH_LINK_SUFFIX_OPCODE_BITS,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_condition_failed_branch_with_link_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_condition_failed_branch_with_link_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS - 2,
        ROM_BOUNDARY_BRANCH_WITH_LINK_SUFFIX_OPCODE_BITS,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_condition_failed_branch_with_link_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_condition_failed_branch_with_link_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS - 2,
        ROM_BOUNDARY_BRANCH_WITH_LINK_SUFFIX_OPCODE_BITS,
    )
}

fn build_thumb_game_pak_condition_failed_branch_with_link_test_machine(
    waitcnt: u16,
    rom_byte_count: usize,
    source_instruction_address: u32,
    branch_with_link_suffix_opcode_bits: u16,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    let source_offset = source_instruction_address.wrapping_sub(GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS) as usize % rom_byte_count;

    write_wrapping_halfwords(
        &mut rom_bytes,
        source_offset,
        &[
            THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE,
            CONDITION_FAILED_BRANCH_OPCODE_BITS,
            BRANCH_WITH_LINK_PREFIX_OPCODE_BITS,
            branch_with_link_suffix_opcode_bits,
        ],
    );
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, GamePakPrefetchTargetOpcode::Thumb(0x2606));
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, INITIAL_LINK_REGISTER_VALUE)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_instruction_address + 4)
        })
        .unwrap();

    machine
}

fn write_wrapping_halfwords(
    rom_bytes: &mut [u8],
    start_offset: usize,
    halfwords: &[u16],
) {
    let rom_byte_count = rom_bytes.len();

    for (halfword_index, halfword) in halfwords.iter().enumerate() {
        let byte_offset = (start_offset + (halfword_index * 2)) % rom_byte_count;
        let [lower_byte, upper_byte] = halfword.to_le_bytes();
        rom_bytes[byte_offset] = lower_byte;
        rom_bytes[(byte_offset + 1) % rom_byte_count] = upper_byte;
    }
}
