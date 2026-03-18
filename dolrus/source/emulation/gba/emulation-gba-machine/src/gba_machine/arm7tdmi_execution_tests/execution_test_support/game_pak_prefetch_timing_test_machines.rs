use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::{
    GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE,
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, build_test_cartridge_rom, write_halfwords, write_waitcnt, write_word,
};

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

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_9009u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_A00Au32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_B00Bu32.to_le_bytes());
    rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_C00Cu32.to_le_bytes());
    rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&0xE8B0_00FEu32.to_le_bytes());
    rom_bytes[0x01FF_FFFC..0x0200_0000].copy_from_slice(&0xE3A0_8008u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0x1111_1111);
    write_word(&mut machine, data_address + 4, 0x2222_2222);
    write_word(&mut machine, data_address + 8, 0x3333_3333);
    write_word(&mut machine, data_address + 12, 0x4444_4444);
    write_word(&mut machine, data_address + 16, 0x5555_5555);
    write_word(&mut machine, data_address + 20, 0x6666_6666);
    write_word(&mut machine, data_address + 24, 0x7777_7777);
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

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT);
    write_halfwords(&mut rom_bytes, 0x0000, &[0x46C0, 0x46C0, 0x46C0, 0x46C0]);
    write_halfwords(&mut rom_bytes, 0x01FF_FFFC, &[0xC8FE, 0x46C0]);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0x1111_1111);
    write_word(&mut machine, data_address + 4, 0x2222_2222);
    write_word(&mut machine, data_address + 8, 0x3333_3333);
    write_word(&mut machine, data_address + 12, 0x4444_4444);
    write_word(&mut machine, data_address + 16, 0x5555_5555);
    write_word(&mut machine, data_address + 20, 0x6666_6666);
    write_word(&mut machine, data_address + 24, 0x7777_7777);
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
