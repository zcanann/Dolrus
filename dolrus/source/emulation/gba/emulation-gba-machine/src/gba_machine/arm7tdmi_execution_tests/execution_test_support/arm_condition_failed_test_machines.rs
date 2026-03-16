use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::GbaMachine;
use super::{
    ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS,
    GAME_PAK_PREFETCH_SOURCE_DATA_VALUE, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GamePakPrefetchTargetOpcode, build_test_cartridge_rom, write_game_pak_prefetch_target_opcode, write_waitcnt,
    write_word,
};

pub(in super::super) fn build_arm_game_pak_condition_failed_branch_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0x1A00_0005u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_condition_failed_branch_direct_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0x1A00_0005u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_condition_failed_branch_with_link_direct_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0x1B00_0005u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, 0x1234_5678)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_condition_failed_branch_exchange_direct_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0x112F_FF13u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(3, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_condition_failed_register_move_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        0x11A0_F002,
        &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_immediate_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_data_processing_program_counter_prefetch_test_machine(waitcnt, 0x128F_F014, &[])
}

pub(in super::super) fn build_arm_game_pak_condition_failed_register_move_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_data_processing_program_counter_direct_test_machine(
        waitcnt,
        0x11A0_F002,
        &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_immediate_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_data_processing_program_counter_direct_test_machine(waitcnt, 0x128F_F014, &[])
}

pub(in super::super) fn build_arm_game_pak_condition_failed_load_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_direct_test_machine(
        waitcnt,
        0x1592_F000,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_load_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x1592_F000,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_load_program_counter_writeback_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_direct_test_machine(
        waitcnt,
        0x15B2_F004,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(
            GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4,
            GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        )],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_load_program_counter_writeback_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x15B2_F004,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(
            GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4,
            GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        )],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_halfword_load_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_direct_test_machine(
        waitcnt,
        0x11D2_F0B0,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_halfword_load_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x11D2_F0B0,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_direct_test_machine(
        waitcnt,
        0x11F2_F0B4,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x11F2_F0B4,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_signed_byte_load_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_direct_test_machine(
        waitcnt,
        0x11D2_F0D0,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_signed_byte_load_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x11D2_F0D0,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_direct_test_machine(
        waitcnt,
        0x11F2_F0D4,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x11F2_F0D4,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4, 0x0000_0020)],
    )
}

fn build_arm_game_pak_condition_failed_data_processing_program_counter_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, GamePakPrefetchTargetOpcode::Arm(0xE3A0_8008));
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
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
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_condition_failed_data_processing_program_counter_direct_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            for (register_index, value) in register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_condition_failed_program_counter_load_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
    data_writes: &[(u32, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    for (address, value) in data_writes {
        write_word(&mut machine, *address, *value);
    }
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
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_condition_failed_program_counter_load_direct_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
    data_writes: &[(u32, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    for (address, value) in data_writes {
        write_word(&mut machine, *address, *value);
    }
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            for (register_index, value) in register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_direct_test_machine(
        waitcnt,
        0x11D2_F0F0,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x11D2_F0F0,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_direct_test_machine(
        waitcnt,
        0x11F2_F0F4,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x11F2_F0F4,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_load_multiple_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_direct_test_machine(
        waitcnt,
        0x18B2_8008,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[
            (GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, 0xAAAA_0003),
            (
                GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4,
                GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
            ),
        ],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x18B2_8008,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[
            (GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, 0xAAAA_0003),
            (
                GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4,
                GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
            ),
        ],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        0x11B0_F002,
        &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_data_processing_program_counter_prefetch_test_machine(waitcnt, 0x13B0_F021, &[])
}

pub(in super::super) fn build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_data_processing_program_counter_direct_test_machine(
        waitcnt,
        0x11B0_F002,
        &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_data_processing_program_counter_direct_test_machine(waitcnt, 0x13B0_F021, &[])
}

pub(in super::super) fn build_arm_game_pak_condition_failed_special_load_multiple_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_program_counter_load_direct_test_machine(
        waitcnt,
        0x18D2_8008,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[
            (GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, 0xBBBB_0003),
            (
                GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4,
                GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1,
            ),
        ],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x18D2_8008,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[
            (GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, 0xBBBB_0003),
            (
                GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4,
                GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1,
            ),
        ],
    )
}

fn build_arm_game_pak_condition_failed_status_restoring_data_processing_program_counter_direct_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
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

            for (register_index, value) in register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_condition_failed_status_restoring_program_counter_load_direct_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
    data_writes: &[(u32, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    for (address, value) in data_writes {
        write_word(&mut machine, *address, *value);
    }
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

            for (register_index, value) in register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_condition_failed_status_restoring_data_processing_program_counter_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, GamePakPrefetchTargetOpcode::Thumb(0x2808));
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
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
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_condition_failed_status_restoring_program_counter_load_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
    data_writes: &[(u32, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    for (address, value) in data_writes {
        write_word(&mut machine, *address, *value);
    }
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
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}
