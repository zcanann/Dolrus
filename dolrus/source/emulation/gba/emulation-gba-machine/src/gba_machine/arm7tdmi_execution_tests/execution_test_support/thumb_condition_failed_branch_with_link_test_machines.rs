use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::{
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GamePakPrefetchTargetOpcode, build_test_cartridge_rom,
    write_game_pak_prefetch_target_opcode, write_waitcnt,
};

const CONDITION_FAILED_BRANCH_OPCODE_BITS: u16 = 0xD10D;
const BRANCH_WITH_LINK_PREFIX_OPCODE_BITS: u16 = 0xF000;
const BRANCH_WITH_LINK_SUFFIX_OPCODE_BITS: u16 = 0xF80D;
const INITIAL_LINK_REGISTER_VALUE: u32 = 0x1234_5678;

pub(in super::super) fn build_thumb_game_pak_condition_failed_branch_with_link_direct_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);

    write_wrapping_halfwords(
        &mut rom_bytes,
        0x0000,
        &[
            CONDITION_FAILED_BRANCH_OPCODE_BITS,
            BRANCH_WITH_LINK_PREFIX_OPCODE_BITS,
            BRANCH_WITH_LINK_SUFFIX_OPCODE_BITS,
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
            register_file.write_register(ARM_LINK_REGISTER_INDEX, INITIAL_LINK_REGISTER_VALUE)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 4)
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
