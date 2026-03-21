use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::{
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GamePakPrefetchTargetOpcode, build_test_cartridge_rom,
    write_game_pak_prefetch_target_opcode, write_halfwords, write_waitcnt,
};

const CONDITION_FAILED_BRANCH_OPCODE_BITS: u16 = 0xD10D;
const BRANCH_EXCHANGE_OPCODE_BITS: u16 = 0x4718;
const SAME_BANK_BRANCH_TARGET_ADDRESS: u32 = 0x0800_0020;

pub(in super::super) fn build_thumb_game_pak_condition_failed_branch_exchange_direct_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);

    write_halfwords(&mut rom_bytes, 0x0000, &[CONDITION_FAILED_BRANCH_OPCODE_BITS, BRANCH_EXCHANGE_OPCODE_BITS]);
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004));
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(3, SAME_BANK_BRANCH_TARGET_ADDRESS)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();

    machine
}
