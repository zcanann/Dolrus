use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::arm_condition_failed_rom_boundary_test_machine_support::{
    GAME_PAK_PREFETCH_ROM0_TO_ROM1_TARGET_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM1_TO_ROM2_TARGET_INSTRUCTION_ADDRESS,
    build_arm_condition_failed_rom0_to_rom1_prefetch_test_machine, build_arm_condition_failed_rom1_to_rom2_prefetch_test_machine,
};
use super::{
    ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE, GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
    GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GBA_BIOS_BYTE_COUNT, GamePakPrefetchTargetOpcode,
    THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE, build_test_cartridge_rom, write_game_pak_prefetch_target_opcode, write_halfwords, write_waitcnt, write_word,
};

const BRANCH_EXCHANGE_OPCODE_BITS: u32 = 0xE12F_FF12;
const THUMB_BRANCH_TARGET_OPCODE_BITS: u16 = 0x2505;

pub(in super::super) fn build_arm_game_pak_exception_prefetch_test_machine(
    waitcnt: u16,
    exception_opcode: u32,
    vector_instruction_address: u32,
    vector_opcode: u32,
) -> GbaMachine {
    build_arm_game_pak_exception_test_machine(
        waitcnt,
        Some(ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE),
        exception_opcode,
        vector_instruction_address,
        vector_opcode,
    )
}

pub(in super::super) fn build_arm_game_pak_exception_direct_test_machine(
    waitcnt: u16,
    exception_opcode: u32,
    vector_instruction_address: u32,
    vector_opcode: u32,
) -> GbaMachine {
    build_arm_game_pak_exception_test_machine(waitcnt, None, exception_opcode, vector_instruction_address, vector_opcode)
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_exception_prefetch_test_machine(
    waitcnt: u16,
    exception_opcode: u32,
    vector_instruction_address: u32,
    vector_opcode: u32,
) -> GbaMachine {
    build_arm_game_pak_boundary_exception_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0x01FF_FFF8,
        exception_opcode,
        vector_instruction_address,
        vector_opcode,
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_exception_prefetch_test_machine(
    waitcnt: u16,
    exception_opcode: u32,
    vector_instruction_address: u32,
    vector_opcode: u32,
) -> GbaMachine {
    build_arm_game_pak_boundary_exception_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0x01FF_FFF8,
        exception_opcode,
        vector_instruction_address,
        vector_opcode,
    )
}

fn build_arm_game_pak_boundary_exception_prefetch_test_machine(
    waitcnt: u16,
    boundary_source_instruction_address: u32,
    exception_opcode_offset: usize,
    exception_opcode: u32,
    vector_instruction_address: u32,
    vector_opcode: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    bios_bytes[vector_instruction_address as usize..vector_instruction_address as usize + 4].copy_from_slice(&vector_opcode.to_le_bytes());
    rom_bytes[exception_opcode_offset..exception_opcode_offset + 4].copy_from_slice(&exception_opcode.to_le_bytes());
    machine.load_bios_bytes(&bios_bytes).unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_negative(true);
            program_status_register.set_carry(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, boundary_source_instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_condition_failed_exception_prefetch_test_machine(
    waitcnt: u16,
    exception_opcode: u32,
) -> GbaMachine {
    build_arm_game_pak_condition_failed_exception_test_machine(waitcnt, Some(ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE), exception_opcode)
}

pub(in super::super) fn build_arm_game_pak_condition_failed_exception_direct_test_machine(
    waitcnt: u16,
    exception_opcode: u32,
) -> GbaMachine {
    build_arm_game_pak_condition_failed_exception_test_machine(waitcnt, None, exception_opcode)
}

pub(in super::super) fn build_arm_game_pak_condition_failed_exception_branch_exchange_prefetch_test_machine(
    waitcnt: u16,
    exception_opcode: u32,
) -> GbaMachine {
    build_arm_game_pak_condition_failed_exception_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        exception_opcode,
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_exception_prefetch_test_machine(
    waitcnt: u16,
    exception_opcode: u32,
) -> GbaMachine {
    let mut machine = build_arm_condition_failed_rom0_to_rom1_prefetch_test_machine(waitcnt, exception_opcode, &[], &[]);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_carry(true);
            register_file.apply_cpsr(program_status_register)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_exception_branch_exchange_prefetch_test_machine(
    waitcnt: u16,
    exception_opcode: u32,
) -> GbaMachine {
    build_arm_game_pak_condition_failed_exception_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        exception_opcode,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_TARGET_INSTRUCTION_ADDRESS + 1,
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_exception_prefetch_test_machine(
    waitcnt: u16,
    exception_opcode: u32,
) -> GbaMachine {
    let mut machine = build_arm_condition_failed_rom1_to_rom2_prefetch_test_machine(waitcnt, exception_opcode, &[], &[]);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_carry(true);
            register_file.apply_cpsr(program_status_register)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_exception_branch_exchange_prefetch_test_machine(
    waitcnt: u16,
    exception_opcode: u32,
) -> GbaMachine {
    build_arm_game_pak_condition_failed_exception_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        exception_opcode,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_TARGET_INSTRUCTION_ADDRESS + 1,
    )
}

pub(in super::super) fn build_thumb_game_pak_exception_prefetch_test_machine(
    waitcnt: u16,
    exception_opcode: u16,
    vector_instruction_address: u32,
    vector_opcode: u32,
) -> GbaMachine {
    build_thumb_game_pak_exception_test_machine(
        waitcnt,
        Some(THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE),
        exception_opcode,
        vector_instruction_address,
        vector_opcode,
    )
}

pub(in super::super) fn build_thumb_game_pak_exception_direct_test_machine(
    waitcnt: u16,
    exception_opcode: u16,
    vector_instruction_address: u32,
    vector_opcode: u32,
) -> GbaMachine {
    build_thumb_game_pak_exception_test_machine(waitcnt, None, exception_opcode, vector_instruction_address, vector_opcode)
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_exception_prefetch_test_machine(
    waitcnt: u16,
    exception_opcode: u16,
    vector_instruction_address: u32,
    vector_opcode: u32,
) -> GbaMachine {
    build_thumb_game_pak_boundary_exception_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x01FF_FFFC,
        exception_opcode,
        vector_instruction_address,
        vector_opcode,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_exception_prefetch_test_machine(
    waitcnt: u16,
    exception_opcode: u16,
    vector_instruction_address: u32,
    vector_opcode: u32,
) -> GbaMachine {
    build_thumb_game_pak_boundary_exception_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x01FF_FFFC,
        exception_opcode,
        vector_instruction_address,
        vector_opcode,
    )
}

fn build_thumb_game_pak_boundary_exception_prefetch_test_machine(
    waitcnt: u16,
    boundary_source_instruction_address: u32,
    exception_opcode_offset: usize,
    exception_opcode: u16,
    vector_instruction_address: u32,
    vector_opcode: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    bios_bytes[vector_instruction_address as usize..vector_instruction_address as usize + 4].copy_from_slice(&vector_opcode.to_le_bytes());
    write_halfwords(&mut rom_bytes, exception_opcode_offset, &[exception_opcode]);
    machine.load_bios_bytes(&bios_bytes).unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            program_status_register.set_negative(true);
            program_status_register.set_carry(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, boundary_source_instruction_address + 4)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_exception_test_machine(
    waitcnt: u16,
    prefetch_source_opcode: Option<u32>,
    exception_opcode: u32,
    vector_instruction_address: u32,
    vector_opcode: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);

    if let Some(source_opcode) = prefetch_source_opcode {
        rom_bytes[0x0000..0x0004].copy_from_slice(&source_opcode.to_le_bytes());
        rom_bytes[0x0004..0x0008].copy_from_slice(&exception_opcode.to_le_bytes());
    } else {
        rom_bytes[0x0000..0x0004].copy_from_slice(&exception_opcode.to_le_bytes());
    }

    bios_bytes[vector_instruction_address as usize..vector_instruction_address as usize + 4].copy_from_slice(&vector_opcode.to_le_bytes());
    machine.load_bios_bytes(&bios_bytes).unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    if prefetch_source_opcode.is_some() {
        write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    }

    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_negative(true);
            program_status_register.set_carry(true);
            register_file.apply_cpsr(program_status_register)?;

            if prefetch_source_opcode.is_some() {
                register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            }

            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_condition_failed_exception_test_machine(
    waitcnt: u16,
    prefetch_source_opcode: Option<u32>,
    exception_opcode: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);

    if let Some(source_opcode) = prefetch_source_opcode {
        rom_bytes[0x0000..0x0004].copy_from_slice(&source_opcode.to_le_bytes());
        rom_bytes[0x0004..0x0008].copy_from_slice(&exception_opcode.to_le_bytes());
        rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
        rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    } else {
        rom_bytes[0x0000..0x0004].copy_from_slice(&exception_opcode.to_le_bytes());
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
            program_status_register.set_carry(true);
            register_file.apply_cpsr(program_status_register)?;

            if prefetch_source_opcode.is_some() {
                register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            }

            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_condition_failed_exception_branch_exchange_test_machine(
    waitcnt: u16,
    rom_byte_count: usize,
    source_instruction_address: u32,
    exception_opcode: u32,
    branch_target_address: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    let source_offset = source_instruction_address.wrapping_sub(GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS) as usize % rom_byte_count;

    rom_bytes[source_offset..source_offset + 4].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[source_offset + 4..source_offset + 8].copy_from_slice(&exception_opcode.to_le_bytes());
    rom_bytes[source_offset + 8..source_offset + 12].copy_from_slice(&BRANCH_EXCHANGE_OPCODE_BITS.to_le_bytes());
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, GamePakPrefetchTargetOpcode::Thumb(THUMB_BRANCH_TARGET_OPCODE_BITS));
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            program_status_register.set_carry(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(2, branch_target_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_thumb_game_pak_exception_test_machine(
    waitcnt: u16,
    prefetch_source_opcode: Option<u16>,
    exception_opcode: u16,
    vector_instruction_address: u32,
    vector_opcode: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);

    if let Some(source_opcode) = prefetch_source_opcode {
        write_halfwords(&mut rom_bytes, 0x0000, &[source_opcode, exception_opcode]);
    } else {
        write_halfwords(&mut rom_bytes, 0x0000, &[exception_opcode]);
    }

    bios_bytes[vector_instruction_address as usize..vector_instruction_address as usize + 4].copy_from_slice(&vector_opcode.to_le_bytes());
    machine.load_bios_bytes(&bios_bytes).unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    if prefetch_source_opcode.is_some() {
        write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    }

    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            program_status_register.set_negative(true);
            program_status_register.set_carry(true);
            register_file.apply_cpsr(program_status_register)?;

            if prefetch_source_opcode.is_some() {
                register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            }

            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();

    machine
}
