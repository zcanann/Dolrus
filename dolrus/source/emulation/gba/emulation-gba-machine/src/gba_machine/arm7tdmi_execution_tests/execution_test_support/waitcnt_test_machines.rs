use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_io::GBA_IO_REGISTER_WAITCNT_OFFSET;

use super::super::super::GbaMachine;
use super::{
    GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, build_test_cartridge_rom,
    write_halfwords, write_waitcnt, write_word,
};

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GAME_PAK_ROM1_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const GAME_PAK_ROM2_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;

#[derive(Clone, Copy)]
pub(in super::super) enum WaitcntTestGamePakRegion {
    Rom0,
    Rom1,
    Rom2,
}

impl WaitcntTestGamePakRegion {
    const fn source_instruction_address(self) -> u32 {
        match self {
            Self::Rom0 => GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
            Self::Rom1 => GAME_PAK_ROM1_SOURCE_INSTRUCTION_ADDRESS,
            Self::Rom2 => GAME_PAK_ROM2_SOURCE_INSTRUCTION_ADDRESS,
        }
    }
}

pub(in super::super) fn build_arm_waitcnt_prefetch_write_test_machine_for_region(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> GbaMachine {
    build_arm_waitcnt_prefetch_write_test_machine_with_opcodes_for_region(initial_waitcnt, u32::from(written_waitcnt), region, 0xE1C2_30B0)
}

pub(in super::super) fn build_arm_waitcnt_prefetch_high_byte_write_test_machine_for_region(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> GbaMachine {
    build_arm_waitcnt_prefetch_write_test_machine_with_opcodes_for_region(initial_waitcnt, u32::from(written_waitcnt.to_le_bytes()[1]), region, 0xE5C2_3001)
}

pub(in super::super) fn build_arm_waitcnt_prefetch_low_byte_write_test_machine_for_region(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> GbaMachine {
    build_arm_waitcnt_prefetch_write_test_machine_with_opcodes_for_region(initial_waitcnt, u32::from(written_waitcnt.to_le_bytes()[0]), region, 0xE5C2_3000)
}

pub(in super::super) fn build_thumb_waitcnt_prefetch_write_test_machine_for_region(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> GbaMachine {
    build_thumb_waitcnt_prefetch_write_test_machine_with_opcodes_for_region(initial_waitcnt, u32::from(written_waitcnt), region, 0x801A)
}

pub(in super::super) fn build_thumb_waitcnt_prefetch_high_byte_write_test_machine_for_region(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> GbaMachine {
    build_thumb_waitcnt_prefetch_write_test_machine_with_opcodes_for_region(initial_waitcnt, u32::from(written_waitcnt.to_le_bytes()[1]), region, 0x705A)
}

pub(in super::super) fn build_thumb_waitcnt_prefetch_low_byte_write_test_machine_for_region(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> GbaMachine {
    build_thumb_waitcnt_prefetch_write_test_machine_with_opcodes_for_region(initial_waitcnt, u32::from(written_waitcnt.to_le_bytes()[0]), region, 0x701A)
}

pub(in super::super) fn build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> GbaMachine {
    build_arm_waitcnt_prefetch_control_transfer_test_machine_with_opcode_for_region(initial_waitcnt, u32::from(written_waitcnt), region, 0xE1C2_30B0)
}

pub(in super::super) fn build_arm_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> GbaMachine {
    build_arm_waitcnt_prefetch_control_transfer_test_machine_with_opcode_for_region(
        initial_waitcnt,
        u32::from(written_waitcnt.to_le_bytes()[1]),
        region,
        0xE5C2_3001,
    )
}

pub(in super::super) fn build_arm_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> GbaMachine {
    build_arm_waitcnt_prefetch_control_transfer_test_machine_with_opcode_for_region(
        initial_waitcnt,
        u32::from(written_waitcnt.to_le_bytes()[0]),
        region,
        0xE5C2_3000,
    )
}

pub(in super::super) fn build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> GbaMachine {
    build_thumb_waitcnt_prefetch_control_transfer_test_machine_with_opcode_for_region(initial_waitcnt, u32::from(written_waitcnt), region, 0x801A)
}

pub(in super::super) fn build_thumb_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> GbaMachine {
    build_thumb_waitcnt_prefetch_control_transfer_test_machine_with_opcode_for_region(
        initial_waitcnt,
        u32::from(written_waitcnt.to_le_bytes()[1]),
        region,
        0x705A,
    )
}

pub(in super::super) fn build_thumb_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> GbaMachine {
    build_thumb_waitcnt_prefetch_control_transfer_test_machine_with_opcode_for_region(
        initial_waitcnt,
        u32::from(written_waitcnt.to_le_bytes()[0]),
        region,
        0x701A,
    )
}

fn build_arm_waitcnt_prefetch_write_test_machine_with_opcodes_for_region(
    initial_waitcnt: u16,
    written_register_value: u32,
    region: WaitcntTestGamePakRegion,
    write_opcode: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let source_instruction_address = region.source_instruction_address();
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE590_1000u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&write_opcode.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    rom_bytes[0x0010..0x0014].copy_from_slice(&0xE3A0_6006u32.to_le_bytes());
    rom_bytes[0x0014..0x0018].copy_from_slice(&0xE3A0_7007u32.to_le_bytes());
    rom_bytes[0x0018..0x001C].copy_from_slice(&0xE3A0_0008u32.to_le_bytes());
    rom_bytes[0x001C..0x0020].copy_from_slice(&0xE3A0_1009u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, 0xCAFE_BABE);
    write_waitcnt(&mut machine, initial_waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(2, waitcnt_address)?;
            register_file.write_register(3, written_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_thumb_waitcnt_prefetch_write_test_machine_with_opcodes_for_region(
    initial_waitcnt: u16,
    written_register_value: u32,
    region: WaitcntTestGamePakRegion,
    write_opcode: u16,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let source_instruction_address = region.source_instruction_address();
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    write_halfwords(
        &mut rom_bytes,
        0x0000,
        &[
            0x6801,
            write_opcode,
            0x2404,
            0x2505,
            0x2606,
            0x2707,
            0x2008,
            0x2109,
        ],
    );
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, 0xCAFE_BABE);
    write_waitcnt(&mut machine, initial_waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(2, written_register_value)?;
            register_file.write_register(3, waitcnt_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_instruction_address + 4)
        })
        .unwrap();

    machine
}

fn build_arm_waitcnt_prefetch_control_transfer_test_machine_with_opcode_for_region(
    initial_waitcnt: u16,
    written_register_value: u32,
    region: WaitcntTestGamePakRegion,
    write_opcode: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let source_instruction_address = region.source_instruction_address();
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE590_1000u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&write_opcode.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xEA00_0004u32.to_le_bytes());
    rom_bytes[0x0020..0x0024].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x0024..0x0028].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, 0xCAFE_BABE);
    write_waitcnt(&mut machine, initial_waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(2, waitcnt_address)?;
            register_file.write_register(3, written_register_value)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_thumb_waitcnt_prefetch_control_transfer_test_machine_with_opcode_for_region(
    initial_waitcnt: u16,
    written_register_value: u32,
    region: WaitcntTestGamePakRegion,
    write_opcode: u16,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let source_instruction_address = region.source_instruction_address();
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[0x6801, write_opcode, 0xE004]);
    write_halfwords(&mut rom_bytes, 0x0010, &[0x2404, 0x2505]);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, 0xCAFE_BABE);
    write_waitcnt(&mut machine, initial_waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(2, written_register_value)?;
            register_file.write_register(3, waitcnt_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_instruction_address + 4)
        })
        .unwrap();

    machine
}

pub(in super::super) fn execute_machine_instructions(
    mut machine: GbaMachine,
    instruction_count: u32,
) -> GbaMachine {
    for _instruction_index in 0..instruction_count {
        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    machine
}

pub(in super::super) fn read_waitcnt(machine: &GbaMachine) -> u16 {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| register_bank.read_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET)))
        .unwrap()
}
