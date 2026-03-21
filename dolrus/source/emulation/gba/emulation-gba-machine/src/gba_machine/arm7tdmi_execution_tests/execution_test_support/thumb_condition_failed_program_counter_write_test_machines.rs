use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::{
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GamePakPrefetchTargetOpcode, build_test_cartridge_rom,
    write_game_pak_prefetch_target_opcode, write_halfwords, write_waitcnt,
};

const CONDITION_FAILED_BRANCH_OPCODE_BITS: u16 = 0xD10D;
const HIGH_REGISTER_MOVE_PROGRAM_COUNTER_OPCODE_BITS: u16 = 0x46C7;
const SAME_BANK_BRANCH_TARGET_ADDRESS: u32 = 0x0800_0021;

pub(in super::super) fn build_thumb_game_pak_condition_failed_high_register_move_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_condition_failed_high_register_move_program_counter_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        SAME_BANK_BRANCH_TARGET_ADDRESS,
    )
}

fn build_thumb_game_pak_condition_failed_high_register_move_program_counter_test_machine(
    waitcnt: u16,
    rom_byte_count: usize,
    source_instruction_address: u32,
    branch_target_address: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);

    write_halfwords(
        &mut rom_bytes,
        source_instruction_address.wrapping_sub(GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS) as usize % rom_byte_count,
        &[
            CONDITION_FAILED_BRANCH_OPCODE_BITS,
            HIGH_REGISTER_MOVE_PROGRAM_COUNTER_OPCODE_BITS,
        ],
    );
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, GamePakPrefetchTargetOpcode::Thumb(0x2606));
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(8, branch_target_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_instruction_address + 4)
        })
        .unwrap();

    machine
}
