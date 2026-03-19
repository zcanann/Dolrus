use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::{
    GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE,
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE, build_test_cartridge_rom,
    write_halfwords, write_waitcnt, write_word,
};

pub(in super::super) fn build_thumb_game_pak_condition_failed_branch_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_condition_failed_branch_test_machine(waitcnt, Some(THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE))
}

pub(in super::super) fn build_thumb_game_pak_condition_failed_branch_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_condition_failed_branch_test_machine(waitcnt, None)
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_condition_failed_boundary_branch_test_machine(waitcnt, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS)
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_condition_failed_branch_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_condition_failed_boundary_branch_test_machine(waitcnt, GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS)
}

fn build_thumb_game_pak_condition_failed_boundary_branch_test_machine(
    waitcnt: u16,
    boundary_source_instruction_address: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = boundary_source_instruction_address - 2;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[0x2606]);
    write_halfwords(&mut rom_bytes, 0x01FF_FFFA, &[THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE, 0xD10D, 0x2505]);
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
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

fn build_thumb_game_pak_condition_failed_branch_test_machine(
    waitcnt: u16,
    prefetch_source_opcode: Option<u16>,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);

    if let Some(source_opcode) = prefetch_source_opcode {
        write_halfwords(&mut rom_bytes, 0x0000, &[source_opcode, 0xD10D, 0x2505, 0x2606]);
    } else {
        write_halfwords(&mut rom_bytes, 0x0000, &[0xD10D, 0x2505, 0x2606]);
    }

    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    if prefetch_source_opcode.is_some() {
        write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    }

    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;

            if prefetch_source_opcode.is_some() {
                register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            }

            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();

    machine
}
