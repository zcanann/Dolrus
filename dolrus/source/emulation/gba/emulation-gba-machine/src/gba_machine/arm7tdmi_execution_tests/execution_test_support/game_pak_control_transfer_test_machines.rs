use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::GbaMachine;
use super::{
    ArmGamePakPrefetchControlTransferScenario, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE,
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GBA_BIOS_BYTE_COUNT,
    GamePakPrefetchTargetOpcode, ThumbGamePakPrefetchControlTransferScenario, build_test_cartridge_rom, write_game_pak_prefetch_target_opcode, write_halfword,
    write_halfwords, write_waitcnt, write_word,
};

pub(in super::super) fn build_arm_game_pak_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE590_1000u32.to_le_bytes());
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

pub(in super::super) fn build_arm_game_pak_control_transfer_test_machine(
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

pub(in super::super) fn build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        0xE1B0_F002,
        &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)],
        Some(GamePakPrefetchTargetOpcode::Thumb(0x2505)),
        None,
    )
}

pub(in super::super) fn build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_status_restoring_data_processing_program_counter_prefetch_test_machine(waitcnt, 0xE3B0_F001, &[], None, Some(0x2505))
}

pub(in super::super) fn build_arm_game_pak_status_restoring_register_move_program_counter_control_transfer_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_status_restoring_data_processing_program_counter_control_transfer_test_machine(
        waitcnt,
        0xE1B0_F002,
        &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)],
        Some(GamePakPrefetchTargetOpcode::Thumb(0x2505)),
        None,
    )
}

pub(in super::super) fn build_arm_game_pak_status_restoring_immediate_program_counter_control_transfer_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_status_restoring_data_processing_program_counter_control_transfer_test_machine(waitcnt, 0xE3B0_F001, &[], None, Some(0x2505))
}

pub(in super::super) fn build_arm_game_pak_program_counter_load_prefetch_test_machine(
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

pub(in super::super) fn build_arm_game_pak_load_multiple_program_counter_control_transfer_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0840;
    let data_address = 0x0800_0100;
    let target_instruction_address: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0020..0x0024].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0xAAAA_0001u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&target_instruction_address.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, instruction_address, 0xE8B0_8002);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let target_instruction_address = 0x0800_0020;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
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

pub(in super::super) fn build_arm_game_pak_special_load_multiple_program_counter_control_transfer_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0860;
    let data_address = 0x0800_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0020..0x0022].copy_from_slice(&0x2207u16.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0xBBBB_0002u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0x0800_0021u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, instruction_address, 0xE8D0_8002);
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

pub(in super::super) fn build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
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

pub(in super::super) fn build_thumb_game_pak_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[0x6801]);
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

pub(in super::super) fn build_thumb_game_pak_control_transfer_test_machine(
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

pub(in super::super) fn build_thumb_game_pak_pop_program_counter_control_transfer_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0880;
    let data_address = 0x0800_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0020..0x0022].copy_from_slice(&0x2105u16.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0xCAFE_BABEu32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&(GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1).to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_halfword(&mut machine, instruction_address, 0xBD01);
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

pub(in super::super) fn build_thumb_game_pak_pop_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0002].copy_from_slice(&0xBD01u16.to_le_bytes());
    rom_bytes[0x0020..0x0022].copy_from_slice(&0x2105u16.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0xCAFE_BABE);
    write_word(&mut machine, data_address + 4, 0x0800_0021);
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

pub(in super::super) fn build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(
    opcode: u32,
    loaded_value: u32,
    writeback: bool,
    waitcnt: u16,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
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
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE590_1000u32.to_le_bytes());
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
