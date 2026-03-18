use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::GbaMachine;
use super::{
    ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE, GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
    GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE,
    build_test_cartridge_rom, write_waitcnt, write_word,
};

pub(super) const GAME_PAK_PREFETCH_ROM0_TO_ROM1_TARGET_INSTRUCTION_ADDRESS: u32 = 0x0A00_0020;

pub(super) fn build_arm_condition_failed_rom0_to_rom1_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
    data_writes: &[(u32, u32)],
) -> GbaMachine {
    let mut machine = build_arm_condition_failed_rom0_to_rom1_prefetch_machine(opcode, data_writes);
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4;
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            for (register_index, value) in register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(super) fn build_arm_condition_failed_status_restoring_rom0_to_rom1_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
    data_writes: &[(u32, u32)],
) -> GbaMachine {
    let mut machine = build_arm_condition_failed_rom0_to_rom1_prefetch_machine(opcode, data_writes);
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4;
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;

            let mut current_program_status_register = register_file.program_status_register();
            current_program_status_register.set_zero(true);
            current_program_status_register.set_overflow(true);
            register_file.apply_cpsr(current_program_status_register)?;

            let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
            saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
            saved_program_status_register.set_carry(true);
            register_file.set_saved_program_status_register(saved_program_status_register)?;

            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            for (register_index, value) in register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_arm_condition_failed_rom0_to_rom1_prefetch_machine(
    opcode: u32,
    data_writes: &[(u32, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    rom_bytes[0x01FF_FFF4..0x01FF_FFF8].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x01FF_FFFC..0x0200_0000].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    for (address, value) in data_writes {
        write_word(&mut machine, *address, *value);
    }

    machine
}
