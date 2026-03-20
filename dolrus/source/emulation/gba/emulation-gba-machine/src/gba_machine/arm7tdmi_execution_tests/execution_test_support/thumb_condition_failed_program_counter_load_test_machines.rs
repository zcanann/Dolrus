use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::{
    GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE,
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GamePakPrefetchTargetOpcode, THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE,
    build_test_cartridge_rom, write_game_pak_prefetch_target_opcode, write_halfwords, write_waitcnt, write_word,
};

const CONDITION_FAILED_BRANCH_OPCODE_BITS: u16 = 0xD10D;
const POP_PROGRAM_COUNTER_OPCODE_BITS: u16 = 0xBD01;
const EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS: u16 = 0xCA00;
const CONTROL_TRANSFER_DATA_ADDRESS: u32 = 0x0300_0100;
const SAME_BANK_BRANCH_TARGET_ADDRESS: u32 = 0x0800_0021;
const ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS: u32 = 0x0A00_0021;
const ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS: u32 = 0x0C00_0021;
const EMPTY_LOAD_MULTIPLE_BASE_REGISTER_INDEX: usize = 2;

pub(in super::super) fn build_thumb_game_pak_condition_failed_pop_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_condition_failed_pop_program_counter_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        SAME_BANK_BRANCH_TARGET_ADDRESS,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_condition_failed_pop_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_condition_failed_pop_program_counter_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS - 2,
        ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_condition_failed_pop_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_condition_failed_pop_program_counter_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS - 2,
        ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS,
    )
}

pub(in super::super) fn build_thumb_game_pak_condition_failed_empty_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_condition_failed_empty_load_multiple_program_counter_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        SAME_BANK_BRANCH_TARGET_ADDRESS,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_condition_failed_empty_load_multiple_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_thumb_game_pak_condition_failed_empty_load_multiple_program_counter_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS - 2,
        ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_condition_failed_empty_load_multiple_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_thumb_game_pak_condition_failed_empty_load_multiple_program_counter_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS - 2,
        ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS,
    )
}

fn build_thumb_game_pak_condition_failed_pop_program_counter_test_machine(
    waitcnt: u16,
    rom_byte_count: usize,
    source_instruction_address: u32,
    branch_target_address: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    let source_offset = source_instruction_address.wrapping_sub(GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS) as usize % rom_byte_count;

    write_halfwords(
        &mut rom_bytes,
        source_offset,
        &[
            THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE,
            CONDITION_FAILED_BRANCH_OPCODE_BITS,
            POP_PROGRAM_COUNTER_OPCODE_BITS,
        ],
    );
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, GamePakPrefetchTargetOpcode::Thumb(0x2105));
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    write_word(&mut machine, CONTROL_TRANSFER_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    write_word(&mut machine, CONTROL_TRANSFER_DATA_ADDRESS + 4, branch_target_address);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, CONTROL_TRANSFER_DATA_ADDRESS)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_instruction_address + 4)
        })
        .unwrap();

    machine
}

fn build_thumb_game_pak_condition_failed_empty_load_multiple_program_counter_test_machine(
    waitcnt: u16,
    rom_byte_count: usize,
    source_instruction_address: u32,
    branch_target_address: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    let source_offset = source_instruction_address.wrapping_sub(GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS) as usize % rom_byte_count;

    write_halfwords(
        &mut rom_bytes,
        source_offset,
        &[
            THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE,
            CONDITION_FAILED_BRANCH_OPCODE_BITS,
            EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        ],
    );
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, GamePakPrefetchTargetOpcode::Thumb(0x2105));
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    write_word(&mut machine, CONTROL_TRANSFER_DATA_ADDRESS, branch_target_address);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(EMPTY_LOAD_MULTIPLE_BASE_REGISTER_INDEX, CONTROL_TRANSFER_DATA_ADDRESS)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_instruction_address + 4)
        })
        .unwrap();

    machine
}
