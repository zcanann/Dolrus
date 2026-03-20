use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::GbaMachine;
use super::{
    ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS,
    GAME_PAK_PREFETCH_SOURCE_DATA_VALUE, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GamePakPrefetchTargetOpcode,
    arm_condition_failed_rom_boundary_test_machine_support::{
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_TARGET_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM1_TO_ROM2_TARGET_INSTRUCTION_ADDRESS,
        build_arm_condition_failed_status_restoring_rom0_to_rom1_prefetch_test_machine,
        build_arm_condition_failed_status_restoring_rom1_to_rom2_prefetch_test_machine,
    },
    build_test_cartridge_rom, write_game_pak_prefetch_target_opcode, write_waitcnt, write_word,
};

pub(in super::super) fn build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_data_processing_program_counter_test_machine(
        waitcnt,
        Some(ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE),
        0x11B0_F002,
        &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_data_processing_program_counter_test_machine(
        waitcnt,
        Some(ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE),
        0x13B0_F021,
        &[],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_data_processing_program_counter_test_machine(
        waitcnt,
        None,
        0x11B0_F002,
        &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_data_processing_program_counter_test_machine(waitcnt, None, 0x13B0_F021, &[])
}

pub(in super::super) fn build_arm_game_pak_condition_failed_special_load_multiple_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_program_counter_load_test_machine(
        waitcnt,
        None,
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

pub(in super::super) fn build_arm_game_pak_condition_failed_empty_special_load_multiple_program_counter_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_program_counter_load_test_machine(
        waitcnt,
        None,
        0x18D2_0000,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(
            GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS,
            GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1,
        )],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_program_counter_load_test_machine(
        waitcnt,
        Some(ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE),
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

pub(in super::super) fn build_arm_game_pak_condition_failed_empty_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_program_counter_load_test_machine(
        waitcnt,
        Some(ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE),
        0x18D2_0000,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(
            GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS,
            GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1,
        )],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_condition_failed_status_restoring_rom0_to_rom1_prefetch_test_machine(
        waitcnt,
        0x11B0_F002,
        &[(2, GAME_PAK_PREFETCH_ROM0_TO_ROM1_TARGET_INSTRUCTION_ADDRESS + 1)],
        &[],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_condition_failed_status_restoring_rom0_to_rom1_prefetch_test_machine(waitcnt, 0x13B0_F021, &[], &[])
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_special_load_multiple_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_condition_failed_status_restoring_rom0_to_rom1_prefetch_test_machine(
        waitcnt,
        0x18D2_8008,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[
            (GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, 0xBBBB_0003),
            (
                GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4,
                GAME_PAK_PREFETCH_ROM0_TO_ROM1_TARGET_INSTRUCTION_ADDRESS + 1,
            ),
        ],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_empty_special_load_multiple_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_condition_failed_status_restoring_rom0_to_rom1_prefetch_test_machine(
        waitcnt,
        0x18D2_0000,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(
            GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS,
            GAME_PAK_PREFETCH_ROM0_TO_ROM1_TARGET_INSTRUCTION_ADDRESS + 1,
        )],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_special_load_multiple_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_condition_failed_status_restoring_rom1_to_rom2_prefetch_test_machine(
        waitcnt,
        0x18D2_8008,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[
            (GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, 0xBBBB_0003),
            (
                GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4,
                GAME_PAK_PREFETCH_ROM1_TO_ROM2_TARGET_INSTRUCTION_ADDRESS + 1,
            ),
        ],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_empty_special_load_multiple_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_condition_failed_status_restoring_rom1_to_rom2_prefetch_test_machine(
        waitcnt,
        0x18D2_0000,
        &[(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)],
        &[(
            GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS,
            GAME_PAK_PREFETCH_ROM1_TO_ROM2_TARGET_INSTRUCTION_ADDRESS + 1,
        )],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_condition_failed_status_restoring_rom1_to_rom2_prefetch_test_machine(
        waitcnt,
        0x11B0_F002,
        &[(2, GAME_PAK_PREFETCH_ROM1_TO_ROM2_TARGET_INSTRUCTION_ADDRESS + 1)],
        &[],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_condition_failed_status_restoring_rom1_to_rom2_prefetch_test_machine(waitcnt, 0x13B0_F021, &[], &[])
}

fn build_arm_game_pak_condition_failed_status_restoring_data_processing_program_counter_test_machine(
    waitcnt: u16,
    prefetch_source_opcode: Option<u32>,
    opcode: u32,
    register_writes: &[(usize, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);

    if let Some(source_opcode) = prefetch_source_opcode {
        rom_bytes[0x0000..0x0004].copy_from_slice(&source_opcode.to_le_bytes());
        rom_bytes[0x0004..0x0008].copy_from_slice(&opcode.to_le_bytes());
        rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
        rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
        write_game_pak_prefetch_target_opcode(&mut rom_bytes, GamePakPrefetchTargetOpcode::Thumb(0x2808));
    } else {
        rom_bytes[0x0000..0x0004].copy_from_slice(&opcode.to_le_bytes());
        rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
        rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    }

    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    if prefetch_source_opcode.is_some() {
        write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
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

            if prefetch_source_opcode.is_some() {
                register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            }

            for (register_index, value) in register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_condition_failed_status_restoring_program_counter_load_test_machine(
    waitcnt: u16,
    prefetch_source_opcode: Option<u32>,
    opcode: u32,
    register_writes: &[(usize, u32)],
    data_writes: &[(u32, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);

    if let Some(source_opcode) = prefetch_source_opcode {
        rom_bytes[0x0000..0x0004].copy_from_slice(&source_opcode.to_le_bytes());
        rom_bytes[0x0004..0x0008].copy_from_slice(&opcode.to_le_bytes());
        rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
        rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    } else {
        rom_bytes[0x0000..0x0004].copy_from_slice(&opcode.to_le_bytes());
        rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
        rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    }

    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    if prefetch_source_opcode.is_some() {
        write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    }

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

            if prefetch_source_opcode.is_some() {
                register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            }

            for (register_index, value) in register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}
