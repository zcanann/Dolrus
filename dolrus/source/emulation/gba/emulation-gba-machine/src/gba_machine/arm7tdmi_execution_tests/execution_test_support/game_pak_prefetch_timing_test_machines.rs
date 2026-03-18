use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::GbaMachine;
use super::{
    ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE, ArmGamePakPrefetchControlTransferScenario, GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
    GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GamePakPrefetchTargetOpcode,
    THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE, ThumbGamePakPrefetchControlTransferScenario, build_test_cartridge_rom, write_game_pak_prefetch_target_opcode,
    write_halfwords, write_waitcnt, write_word,
};

const BLOCK_TRANSFER_TEST_WORDS: [u32; 8] = [
    0x1111_1111,
    0x2222_2222,
    0x3333_3333,
    0x4444_4444,
    0x5555_5555,
    0x6666_6666,
    0x7777_7777,
    0x8888_8888,
];

fn arm_block_transfer_register_mask(register_count: u8) -> u16 {
    let clamped_register_count = register_count.min(8);
    let mut register_mask = 0u16;

    for register_offset in 0..usize::from(clamped_register_count) {
        let register_number = register_offset + 1;
        register_mask |= 1u16 << register_number;
    }

    register_mask
}

fn thumb_block_transfer_register_mask(register_count: u8) -> u8 {
    arm_block_transfer_register_mask(register_count.min(7)) as u8
}

fn write_block_transfer_test_words(
    machine: &mut GbaMachine,
    data_address: u32,
    register_count: u8,
) {
    let clamped_register_count = usize::from(register_count.min(BLOCK_TRANSFER_TEST_WORDS.len() as u8));

    for data_word_position in 0..clamped_register_count {
        write_word(
            machine,
            data_address + ((data_word_position as u32) * 4),
            BLOCK_TRANSFER_TEST_WORDS[data_word_position],
        );
    }
}

pub(in super::super) fn build_arm_game_pak_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_thumb_game_pak_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[0x2303, 0x2404, 0x2505]);
    write_halfwords(&mut rom_bytes, 0x01FF_FFFC, &[0x6801, 0x2202]);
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

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0020, &[0x2105]);
    write_halfwords(&mut rom_bytes, 0x01FF_FFFC, &[0xC800]);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0x0A00_0021);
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

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_pop_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0020, &[0x2105]);
    write_halfwords(&mut rom_bytes, 0x01FF_FFFC, &[0xBD01]);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0xCAFE_BABE);
    write_word(&mut machine, data_address + 4, 0x0A00_0021);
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

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x01FF_FFFC, scenario.control_transfer_opcodes);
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
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let register_count = 7;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[0x2202, 0x2303, 0x2404, 0x2505]);
    write_halfwords(
        &mut rom_bytes,
        0x01FF_FFFC,
        &[
            u16::from(0xC000u16 | u16::from(thumb_block_transfer_register_mask(register_count))),
            0x2101,
        ],
    );
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, data_address)?;
            for register_offset in 0..usize::from(register_count.min(7)) {
                let register_number = register_offset + 1;
                register_file.write_register(register_number, BLOCK_TRANSFER_TEST_WORDS[register_offset])?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0020..0x0024].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&0xE8B0_0000u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0x0A00_0020);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_program_counter_load_prefetch_test_machine(
    opcode: u32,
    writeback: bool,
    waitcnt: u16,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0020..0x0024].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&opcode.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    let data_write_address = data_address + if writeback { 4 } else { 0 };
    write_word(&mut machine, data_write_address, 0x0A00_0020);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&scenario.control_transfer_opcode.to_le_bytes());
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, scenario.target_opcode);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            for (register_index, value) in scenario.register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_status_restoring_register_move_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        0xE1B0_F002,
        &[(2, 0x0A00_0021)],
        GamePakPrefetchTargetOpcode::Thumb(0x2505),
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0020..0x0024].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&0xE8B0_8002u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0xAAAA_0001);
    write_word(&mut machine, data_address + 4, 0x0A00_0020);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0020..0x0022].copy_from_slice(&0x2207u16.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&0xE8D0_8002u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0xBBBB_0002);
    write_word(&mut machine, data_address + 4, 0x0A00_0021);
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

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let register_count = 7;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_2002u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&(0xE8A0_0000u32 | u32::from(arm_block_transfer_register_mask(register_count))).to_le_bytes());
    rom_bytes[0x01FF_FFFC..0x0200_0000].copy_from_slice(&0xE3A0_1001u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            for register_offset in 0..usize::from(register_count.min(8)) {
                let register_number = register_offset + 1;
                register_file.write_register(register_number, BLOCK_TRANSFER_TEST_WORDS[register_offset])?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_rom0_to_rom1_status_restoring_data_processing_program_counter_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
    target_opcode: GamePakPrefetchTargetOpcode,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&opcode.to_le_bytes());
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, target_opcode);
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
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let register_count = 7;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_9009u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_A00Au32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_B00Bu32.to_le_bytes());
    rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_C00Cu32.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&(0xE8B0_0000u32 | u32::from(arm_block_transfer_register_mask(register_count.min(7)))).to_le_bytes());
    rom_bytes[0x01FF_FFFC..0x0200_0000].copy_from_slice(&0xE3A0_8008u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_block_transfer_test_words(&mut machine, data_address, register_count.min(7));
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_arm_game_pak_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_arm_game_pak_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_arm_game_pak_iwram_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_thumb_game_pak_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_thumb_game_pak_condition_failed_branch_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    write_halfwords(&mut rom_bytes, 0x0000, &[0x6801, 0xD10D, 0x2505, 0x2606]);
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

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_condition_failed_branch_family_prefetch_test_machine(waitcnt, 0x1A00_0005, &[])
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_branch_with_link_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_condition_failed_branch_family_prefetch_test_machine(waitcnt, 0x1B00_0005, &[(14, 0x1234_5678)])
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_condition_failed_branch_family_prefetch_test_machine(waitcnt, 0x112F_FF13, &[(3, 0x0A00_0021)])
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_register_move_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_condition_failed_data_processing_program_counter_prefetch_test_machine(waitcnt, 0x11A0_F002, &[(2, 0x0A00_0020)])
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_immediate_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_condition_failed_data_processing_program_counter_prefetch_test_machine(waitcnt, 0x128F_F014, &[])
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_load_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0300_0100;
    build_arm_game_pak_rom0_to_rom1_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x1592_F000,
        &[(2, data_address)],
        &[(data_address, 0x0A00_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_load_program_counter_writeback_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0300_0100;
    build_arm_game_pak_rom0_to_rom1_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x15B2_F004,
        &[(2, data_address)],
        &[(data_address + 4, 0x0A00_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_halfword_load_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0300_0100;
    build_arm_game_pak_rom0_to_rom1_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x11D2_F0B0,
        &[(2, data_address)],
        &[(data_address, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    let data_address = 0x0300_0100;
    build_arm_game_pak_rom0_to_rom1_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x11F2_F0B4,
        &[(2, data_address)],
        &[(data_address + 4, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0300_0100;
    build_arm_game_pak_rom0_to_rom1_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x11D2_F0D0,
        &[(2, data_address)],
        &[(data_address, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    let data_address = 0x0300_0100;
    build_arm_game_pak_rom0_to_rom1_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x11F2_F0D4,
        &[(2, data_address)],
        &[(data_address + 4, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    let data_address = 0x0300_0100;
    build_arm_game_pak_rom0_to_rom1_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x11D2_F0F0,
        &[(2, data_address)],
        &[(data_address, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    let data_address = 0x0300_0100;
    build_arm_game_pak_rom0_to_rom1_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x11F2_F0F4,
        &[(2, data_address)],
        &[(data_address + 4, 0x0000_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0300_0100;
    build_arm_game_pak_rom0_to_rom1_condition_failed_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x18B2_8008,
        &[(2, data_address)],
        &[(data_address, 0xAAAA_0003), (data_address + 4, 0x0A00_0020)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        0x11B0_F002,
        &[(2, 0x0A00_0021)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_data_processing_program_counter_prefetch_test_machine(waitcnt, 0x13B0_F021, &[])
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_special_load_multiple_program_counter_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    let data_address = 0x0300_0100;
    build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_program_counter_load_prefetch_test_machine(
        waitcnt,
        0x18D2_8008,
        &[(2, data_address)],
        &[(data_address, 0xBBBB_0003), (data_address + 4, 0x0A00_0021)],
    )
}

pub(in super::super) fn build_thumb_game_pak_condition_failed_branch_direct_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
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

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS - 2;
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

pub(in super::super) fn build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

fn build_arm_game_pak_rom0_to_rom1_condition_failed_branch_family_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    rom_bytes[0x01FF_FFF4..0x01FF_FFF8].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x01FF_FFFC..0x0200_0000].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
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
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_rom0_to_rom1_condition_failed_data_processing_program_counter_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    rom_bytes[0x01FF_FFF4..0x01FF_FFF8].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x01FF_FFFC..0x0200_0000].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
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
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_rom0_to_rom1_condition_failed_program_counter_load_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
    data_writes: &[(u32, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4;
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

fn build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_data_processing_program_counter_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    rom_bytes[0x01FF_FFF4..0x01FF_FFF8].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&opcode.to_le_bytes());
    rom_bytes[0x01FF_FFFC..0x0200_0000].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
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
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_program_counter_load_prefetch_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
    data_writes: &[(u32, u32)],
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4;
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

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let register_count = 7;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[0x46C0, 0x46C0, 0x46C0, 0x46C0]);
    write_halfwords(
        &mut rom_bytes,
        0x01FF_FFFC,
        &[
            u16::from(0xC800u16 | u16::from(thumb_block_transfer_register_mask(register_count))),
            0x46C0,
        ],
    );
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_block_transfer_test_words(&mut machine, data_address, register_count.min(7));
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
