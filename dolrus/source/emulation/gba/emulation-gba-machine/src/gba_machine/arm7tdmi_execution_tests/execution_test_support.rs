use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};
use emulation_gba_io::GBA_IO_REGISTER_WAITCNT_OFFSET;

use super::super::GbaMachine;

mod arm_condition_failed_branch_test_machines;
mod arm_condition_failed_program_counter_load_test_machines;
mod arm_condition_failed_program_counter_write_test_machines;
mod arm_condition_failed_status_restoring_test_machines;
mod exception_test_machines;
mod waitcnt_test_machines;

pub(super) use arm_condition_failed_branch_test_machines::*;
pub(super) use arm_condition_failed_program_counter_load_test_machines::*;
pub(super) use arm_condition_failed_program_counter_write_test_machines::*;
pub(super) use arm_condition_failed_status_restoring_test_machines::*;
pub(super) use exception_test_machines::{
    build_arm_game_pak_condition_failed_exception_direct_test_machine, build_arm_game_pak_condition_failed_exception_prefetch_test_machine,
    build_arm_game_pak_exception_direct_test_machine, build_arm_game_pak_exception_prefetch_test_machine, build_thumb_game_pak_exception_direct_test_machine,
    build_thumb_game_pak_exception_prefetch_test_machine,
};
pub(super) use waitcnt_test_machines::{
    WaitcntTestGamePakRegion, build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region, build_arm_waitcnt_prefetch_write_test_machine_for_region,
    build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region, build_thumb_waitcnt_prefetch_write_test_machine_for_region,
    execute_machine_instructions, read_waitcnt,
};

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT: usize = 0x0002_0000;
const GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT: usize = 0x0200_0000;
const GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
const GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
pub(super) const GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS: u32 = 0x0800_0020;
const GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS: u32 = 0x0300_0100;
const GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS: u32 = 0x0200_0300;
const GAME_PAK_PREFETCH_SOURCE_DATA_VALUE: u32 = 0xCAFE_BABE;
const ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE: u32 = 0xE590_1000;
const THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE: u16 = 0x6801;

#[derive(Clone, Copy)]
pub(super) enum GamePakPrefetchTargetOpcode {
    Arm(u32),
    Thumb(u16),
}

#[derive(Clone, Copy)]
pub(super) struct ArmGamePakPrefetchControlTransferScenario<'scenario> {
    pub control_transfer_opcode: u32,
    pub target_opcode: GamePakPrefetchTargetOpcode,
    pub register_writes: &'scenario [(usize, u32)],
}

#[derive(Clone, Copy)]
pub(super) struct ThumbGamePakPrefetchControlTransferScenario<'scenario> {
    pub control_transfer_opcodes: &'scenario [u16],
    pub target_opcode: GamePakPrefetchTargetOpcode,
    pub register_writes: &'scenario [(usize, u32)],
}

pub(super) fn write_halfword(
    machine: &mut GbaMachine,
    address: u32,
    value: u16,
) {
    let [lower_byte, upper_byte] = value.to_le_bytes();
    machine.memory_map.write_u8(address, lower_byte).unwrap();
    machine.memory_map.write_u8(address + 1, upper_byte).unwrap();
}

pub(super) fn write_word(
    machine: &mut GbaMachine,
    address: u32,
    value: u32,
) {
    let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
    machine.memory_map.write_u8(address, byte_0).unwrap();
    machine.memory_map.write_u8(address + 1, byte_1).unwrap();
    machine.memory_map.write_u8(address + 2, byte_2).unwrap();
    machine.memory_map.write_u8(address + 3, byte_3).unwrap();
}

pub(super) fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = vec![0u8; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_002Eu32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = compute_header_complement_check(&rom_bytes);

    rom_bytes
}

pub(super) fn build_arm_game_pak_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0200_0300;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE590_1000u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_2002u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0x1234_5678);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(super) fn build_thumb_game_pak_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0200_0300;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0002].copy_from_slice(&0x6801u16.to_le_bytes());
    rom_bytes[0x0002..0x0004].copy_from_slice(&0x2202u16.to_le_bytes());
    rom_bytes[0x0004..0x0006].copy_from_slice(&0x2303u16.to_le_bytes());
    rom_bytes[0x0006..0x0008].copy_from_slice(&0x2404u16.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0xCAFE_BABE);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

pub(super) fn build_thumb_game_pak_rom0_to_rom1_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[0x2303, 0x2404, 0x2505]);
    write_halfwords(&mut rom_bytes, 0x01FF_FFFC, &[THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE, 0x2202]);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

pub(super) fn build_thumb_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[0x2303, 0x2404, 0x2505, 0x2606]);
    write_halfwords(&mut rom_bytes, 0x01FF_FFFC, &[0xC000, 0x2202]);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

pub(super) fn build_thumb_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[0x2202, 0x2303, 0x2404, 0x2505]);
    write_halfwords(&mut rom_bytes, 0x01FF_FFFC, &[0xC0FE, 0x2101]);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, data_address)?;
            register_file.write_register(1, 0x1111_1111)?;
            register_file.write_register(2, 0x2222_2222)?;
            register_file.write_register(3, 0x3333_3333)?;
            register_file.write_register(4, 0x4444_4444)?;
            register_file.write_register(5, 0x5555_5555)?;
            register_file.write_register(6, 0x6666_6666)?;
            register_file.write_register(7, 0x7777_7777)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

pub(super) fn build_arm_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_2002u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&0xE8A0_0000u32.to_le_bytes());
    rom_bytes[0x01FF_FFFC..0x0200_0000].copy_from_slice(&0xE3A0_1001u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(super) fn build_arm_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_2002u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&0xE8A0_00FEu32.to_le_bytes());
    rom_bytes[0x01FF_FFFC..0x0200_0000].copy_from_slice(&0xE3A0_1001u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(1, 0x1111_1111)?;
            register_file.write_register(2, 0x2222_2222)?;
            register_file.write_register(3, 0x3333_3333)?;
            register_file.write_register(4, 0x4444_4444)?;
            register_file.write_register(5, 0x5555_5555)?;
            register_file.write_register(6, 0x6666_6666)?;
            register_file.write_register(7, 0x7777_7777)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(super) fn build_arm_game_pak_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE001_0392u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_2002u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, 2)?;
            register_file.write_register(3, 0x1234_5678)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(super) fn build_arm_game_pak_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE59F_1000u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_2002u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0x1234_5678u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();

    machine
}

pub(super) fn build_arm_game_pak_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&scenario.control_transfer_opcode.to_le_bytes());
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, scenario.target_opcode);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            for (register_index, value) in scenario.register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

pub(super) fn build_arm_game_pak_control_transfer_test_machine(
    waitcnt: u16,
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&scenario.control_transfer_opcode.to_le_bytes());
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, scenario.target_opcode);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            for (register_index, value) in scenario.register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    machine
}

pub(super) fn build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        0xE1B0_F002,
        &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)],
        Some(GamePakPrefetchTargetOpcode::Thumb(0x2505)),
        None,
    )
}

pub(super) fn build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_status_restoring_data_processing_program_counter_prefetch_test_machine(waitcnt, 0xE3B0_F001, &[], None, Some(0x2505))
}

pub(super) fn build_arm_game_pak_status_restoring_register_move_program_counter_control_transfer_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_status_restoring_data_processing_program_counter_control_transfer_test_machine(
        waitcnt,
        0xE1B0_F002,
        &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)],
        Some(GamePakPrefetchTargetOpcode::Thumb(0x2505)),
        None,
    )
}

pub(super) fn build_arm_game_pak_status_restoring_immediate_program_counter_control_transfer_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_status_restoring_data_processing_program_counter_control_transfer_test_machine(waitcnt, 0xE3B0_F001, &[], None, Some(0x2505))
}

pub(super) fn build_arm_game_pak_program_counter_load_prefetch_test_machine(
    opcode: u32,
    loaded_value: u32,
    writeback: bool,
    waitcnt: u16,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x0020..0x0024].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    let data_write_address = data_address + if writeback { 4 } else { 0 };
    write_word(&mut machine, data_write_address, loaded_value);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}
pub(super) fn build_arm_game_pak_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE1A0_1210u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_1001u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 3)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(super) fn build_arm_game_pak_iwram_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE8B0_0006u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0x1111_2222);
    write_word(&mut machine, data_address + 4, 0x3333_4444);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(super) fn build_thumb_game_pak_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0002].copy_from_slice(&0x4901u16.to_le_bytes());
    rom_bytes[0x0002..0x0004].copy_from_slice(&0x2202u16.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xCAFE_BABEu32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

pub(super) fn build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let target_instruction_address: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE8B0_8002u32.to_le_bytes());
    rom_bytes[0x0020..0x0024].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0xAAAA_0001);
    write_word(&mut machine, data_address + 4, target_instruction_address);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(super) fn build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE8D0_8002u32.to_le_bytes());
    rom_bytes[0x0020..0x0022].copy_from_slice(&0x2207u16.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0xBBBB_0002);
    write_word(&mut machine, data_address + 4, 0x0800_0021);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
            saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
            register_file.set_saved_program_status_register(saved_program_status_register)?;
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(super) fn build_thumb_game_pak_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE]);
    write_halfwords(&mut rom_bytes, 0x0002, scenario.control_transfer_opcodes);
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, scenario.target_opcode);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            for (register_index, value) in scenario.register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();

    machine
}

pub(super) fn build_thumb_game_pak_control_transfer_test_machine(
    waitcnt: u16,
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, scenario.control_transfer_opcodes);
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, scenario.target_opcode);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            for (register_index, value) in scenario.register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();

    machine
}

pub(super) fn build_thumb_game_pak_condition_failed_branch_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE, 0xD10D, 0x2505, 0x2606]);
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
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();

    machine
}

pub(super) fn build_thumb_game_pak_condition_failed_branch_direct_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[0xD10D, 0x2505, 0x2606]);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS + 4)
        })
        .unwrap();

    machine
}

pub(super) fn build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0002].copy_from_slice(&0xC806u16.to_le_bytes());
    rom_bytes[0x0002..0x0004].copy_from_slice(&0x2303u16.to_le_bytes());
    rom_bytes[0x0004..0x0006].copy_from_slice(&0x2404u16.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0x1111_2222);
    write_word(&mut machine, data_address + 4, 0x3333_4444);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

pub(super) fn build_thumb_game_pak_pop_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0002].copy_from_slice(&0xBD01u16.to_le_bytes());
    rom_bytes[0x0020..0x0022].copy_from_slice(&0x2105u16.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0xCAFE_BABEu32);
    write_word(&mut machine, data_address + 4, 0x0800_0021u32);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

pub(super) fn execute_instruction_cycle_counts<const STEP_COUNT: usize>(mut machine: GbaMachine) -> [u32; STEP_COUNT] {
    let mut cycle_counts = [0; STEP_COUNT];

    for cycle_count_index in 0..STEP_COUNT {
        cycle_counts[cycle_count_index] = machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count();
    }

    cycle_counts
}

fn compute_header_complement_check(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, header_byte| running_sum.wrapping_add(*header_byte));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}

fn write_waitcnt(
    machine: &mut GbaMachine,
    waitcnt: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
}

fn write_halfwords(
    rom_bytes: &mut [u8],
    start_offset: usize,
    halfwords: &[u16],
) {
    for (halfword_index, halfword) in halfwords.iter().enumerate() {
        let byte_offset = start_offset + (halfword_index * 2);
        rom_bytes[byte_offset..byte_offset + 2].copy_from_slice(&halfword.to_le_bytes());
    }
}

fn write_game_pak_prefetch_target_opcode(
    rom_bytes: &mut [u8],
    target_opcode: GamePakPrefetchTargetOpcode,
) {
    match target_opcode {
        GamePakPrefetchTargetOpcode::Arm(opcode) => {
            rom_bytes[0x0020..0x0024].copy_from_slice(&opcode.to_le_bytes());
        }
        GamePakPrefetchTargetOpcode::Thumb(opcode) => {
            rom_bytes[0x0020..0x0022].copy_from_slice(&opcode.to_le_bytes());
        }
    }
}

pub(super) fn build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(
    opcode: u32,
    loaded_value: u32,
    writeback: bool,
    waitcnt: u16,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    bios_bytes[0x0020..0x0024].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    rom_bytes[0x0000..0x0004].copy_from_slice(&opcode.to_le_bytes());
    machine.load_bios_bytes(&bios_bytes).unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    let data_write_address = data_address + if writeback { 4 } else { 0 };
    write_word(&mut machine, data_write_address, loaded_value);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_status_restoring_data_processing_program_counter_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
    game_pak_target_opcode: Option<GamePakPrefetchTargetOpcode>,
    bios_target_opcode: Option<u16>,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&opcode.to_le_bytes());
    if let Some(target_opcode) = game_pak_target_opcode {
        write_game_pak_prefetch_target_opcode(&mut rom_bytes, target_opcode);
    }
    if let Some(target_opcode) = bios_target_opcode {
        bios_bytes[0x0000..0x0002].copy_from_slice(&target_opcode.to_le_bytes());
    }
    machine.load_bios_bytes(&bios_bytes).unwrap();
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

fn build_arm_game_pak_status_restoring_data_processing_program_counter_control_transfer_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
    game_pak_target_opcode: Option<GamePakPrefetchTargetOpcode>,
    bios_target_opcode: Option<u16>,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&opcode.to_le_bytes());
    if let Some(target_opcode) = game_pak_target_opcode {
        write_game_pak_prefetch_target_opcode(&mut rom_bytes, target_opcode);
    }
    if let Some(target_opcode) = bios_target_opcode {
        bios_bytes[0x0000..0x0002].copy_from_slice(&target_opcode.to_le_bytes());
    }
    machine.load_bios_bytes(&bios_bytes).unwrap();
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
