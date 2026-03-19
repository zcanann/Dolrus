use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX};

use super::super::super::GbaMachine;
use super::{
    ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE,
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
    arm_condition_failed_rom_boundary_test_machine_support::{
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_TARGET_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM1_TO_ROM2_TARGET_INSTRUCTION_ADDRESS,
        build_arm_condition_failed_rom0_to_rom1_prefetch_test_machine, build_arm_condition_failed_rom1_to_rom2_prefetch_test_machine,
    },
    build_test_cartridge_rom, write_waitcnt, write_word,
};

pub(in super::super) fn build_arm_game_pak_condition_failed_branch_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_branch_family_test_machine(waitcnt, Some(ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE), 0x1A00_0005, &[])
}

pub(in super::super) fn build_arm_game_pak_condition_failed_branch_with_link_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_branch_family_test_machine(
        waitcnt,
        Some(ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE),
        0x1B00_0005,
        &[(ARM_LINK_REGISTER_INDEX, 0x1234_5678)],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_branch_family_test_machine(
        waitcnt,
        Some(ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE),
        0x112F_FF13,
        &[(3, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_condition_failed_rom0_to_rom1_prefetch_test_machine(waitcnt, 0x1A00_0005, &[], &[])
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_branch_with_link_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_condition_failed_rom0_to_rom1_prefetch_test_machine(waitcnt, 0x1B00_0005, &[(ARM_LINK_REGISTER_INDEX, 0x1234_5678)], &[])
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_condition_failed_rom0_to_rom1_prefetch_test_machine(
        waitcnt,
        0x112F_FF13,
        &[(3, GAME_PAK_PREFETCH_ROM0_TO_ROM1_TARGET_INSTRUCTION_ADDRESS + 1)],
        &[],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_branch_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_condition_failed_rom1_to_rom2_prefetch_test_machine(waitcnt, 0x1A00_0005, &[], &[])
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_branch_with_link_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_condition_failed_rom1_to_rom2_prefetch_test_machine(waitcnt, 0x1B00_0005, &[(ARM_LINK_REGISTER_INDEX, 0x1234_5678)], &[])
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_condition_failed_rom1_to_rom2_prefetch_test_machine(
        waitcnt,
        0x112F_FF13,
        &[(3, GAME_PAK_PREFETCH_ROM1_TO_ROM2_TARGET_INSTRUCTION_ADDRESS + 1)],
        &[],
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_branch_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_branch_family_test_machine(waitcnt, None, 0x1A00_0005, &[])
}

pub(in super::super) fn build_arm_game_pak_condition_failed_branch_with_link_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_branch_family_test_machine(waitcnt, None, 0x1B00_0005, &[(ARM_LINK_REGISTER_INDEX, 0x1234_5678)])
}

pub(in super::super) fn build_arm_game_pak_condition_failed_branch_exchange_direct_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_branch_family_test_machine(waitcnt, None, 0x112F_FF13, &[(3, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)])
}

fn build_arm_game_pak_condition_failed_branch_family_test_machine(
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
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;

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
