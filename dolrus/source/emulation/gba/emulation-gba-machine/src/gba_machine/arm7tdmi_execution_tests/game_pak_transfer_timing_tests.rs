use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};
use emulation_gba_io::GBA_IO_REGISTER_WAITCNT_OFFSET;

use super::super::GbaMachine;
use super::execution_test_support::{build_test_cartridge_rom, write_halfword, write_word};

const ARM_GAME_PAK_BLOCK_TRANSFER_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS: u32 = 0x0300_0100;

const SUPERVISOR_STACK_POINTER_VALUE: u32 = 0xAAAA_AAAD;
const SUPERVISOR_LINK_REGISTER_VALUE: u32 = 0xBBBB_BBBE;
const SYSTEM_STORE_STACK_POINTER_VALUE: u32 = 0x6666_6666;
const SYSTEM_STORE_LINK_REGISTER_VALUE: u32 = 0x7777_7777;
const SYSTEM_LOAD_STACK_POINTER_INITIAL_VALUE: u32 = 0xCCCC_CCCD;
const SYSTEM_LOAD_LINK_REGISTER_INITIAL_VALUE: u32 = 0xDDDD_DDDE;

const ARM_SPECIAL_STORE_MULTIPLE_OPCODE_BITS: u32 = 0xE8E0_603E;
const ARM_SPECIAL_LOAD_MULTIPLE_OPCODE_BITS: u32 = 0xE8F0_7F00;

#[test]
fn arm_game_pak_load_multiple_uses_mgba_block_transfer_timing() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0800;
    let data_address = 0x0800_0100;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x1111_2222u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0x3333_4444u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, instruction_address, 0xE8B0_0006);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0xE8B0_0006);
    assert_eq!(instruction_step.cycle_count(), 15);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), data_address + 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1111_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x3333_4444);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 12
    );
}

#[test]
fn thumb_game_pak_load_multiple_uses_mgba_block_transfer_timing() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0820;
    let data_address = 0x0800_0100;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0100..0x0104].copy_from_slice(&0xAAAA_0001u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0xBBBB_0002u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_halfword(&mut machine, instruction_address, 0xC806);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0x0000_C806);
    assert_eq!(instruction_step.cycle_count(), 12);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), data_address + 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xAAAA_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0xBBBB_0002);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
}

#[test]
fn arm_game_pak_source_special_store_multiple_matches_the_same_bank_block_transfer_timing() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_SPECIAL_STORE_MULTIPLE_OPCODE_BITS.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS)?;
            register_file.write_register(1, 0x1111_1111)?;
            register_file.write_register(2, 0x2222_2222)?;
            register_file.write_register(3, 0x3333_3333)?;
            register_file.write_register(4, 0x4444_4444)?;
            register_file.write_register(5, 0x5555_5555)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, SUPERVISOR_STACK_POINTER_VALUE)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, SUPERVISOR_LINK_REGISTER_VALUE)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, SYSTEM_STORE_STACK_POINTER_VALUE)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, SYSTEM_STORE_LINK_REGISTER_VALUE)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_GAME_PAK_BLOCK_TRANSFER_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), ARM_GAME_PAK_BLOCK_TRANSFER_SOURCE_INSTRUCTION_ADDRESS);
    assert_eq!(instruction_step.opcode_bits(), ARM_SPECIAL_STORE_MULTIPLE_OPCODE_BITS);
    assert_eq!(instruction_step.cycle_count(), 13);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 0x1C
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        SUPERVISOR_STACK_POINTER_VALUE
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        SUPERVISOR_LINK_REGISTER_VALUE
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ARM_GAME_PAK_BLOCK_TRANSFER_SOURCE_INSTRUCTION_ADDRESS + 12
    );

    assert_eq!(read_word(&machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS), 0x1111_1111);
    assert_eq!(read_word(&machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 4), 0x2222_2222);
    assert_eq!(read_word(&machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 8), 0x3333_3333);
    assert_eq!(read_word(&machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 12), 0x4444_4444);
    assert_eq!(read_word(&machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 16), 0x5555_5555);
    assert_eq!(
        read_word(&machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 20),
        SYSTEM_STORE_STACK_POINTER_VALUE
    );
    assert_eq!(
        read_word(&machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 24),
        SYSTEM_STORE_LINK_REGISTER_VALUE
    );
}

#[test]
fn arm_game_pak_source_special_load_multiple_matches_the_same_bank_block_transfer_timing() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_SPECIAL_LOAD_MULTIPLE_OPCODE_BITS.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS, 0x1111_1111);
    write_word(&mut machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 4, 0x2222_2222);
    write_word(&mut machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 8, 0x3333_3333);
    write_word(&mut machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 12, 0x4444_4444);
    write_word(&mut machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 16, 0x5555_5555);
    write_word(&mut machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 20, 0x6666_6666);
    write_word(&mut machine, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 24, 0x7777_7777);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, SUPERVISOR_STACK_POINTER_VALUE)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, SUPERVISOR_LINK_REGISTER_VALUE)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, SYSTEM_LOAD_STACK_POINTER_INITIAL_VALUE)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, SYSTEM_LOAD_LINK_REGISTER_INITIAL_VALUE)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_GAME_PAK_BLOCK_TRANSFER_SOURCE_INSTRUCTION_ADDRESS + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), ARM_GAME_PAK_BLOCK_TRANSFER_SOURCE_INSTRUCTION_ADDRESS);
    assert_eq!(instruction_step.opcode_bits(), ARM_SPECIAL_LOAD_MULTIPLE_OPCODE_BITS);
    assert_eq!(instruction_step.cycle_count(), 14);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        ARM_GAME_PAK_BLOCK_TRANSFER_DATA_ADDRESS + 0x1C
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(8).unwrap(), 0x1111_1111);
    assert_eq!(machine.arm7tdmi_register_file().read_register(9).unwrap(), 0x2222_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(10).unwrap(), 0x3333_3333);
    assert_eq!(machine.arm7tdmi_register_file().read_register(11).unwrap(), 0x4444_4444);
    assert_eq!(machine.arm7tdmi_register_file().read_register(12).unwrap(), 0x5555_5555);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        SUPERVISOR_STACK_POINTER_VALUE
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        SUPERVISOR_LINK_REGISTER_VALUE
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        ARM_GAME_PAK_BLOCK_TRANSFER_SOURCE_INSTRUCTION_ADDRESS + 12
    );

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, 0x6666_6666);
            assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX)?, 0x7777_7777);
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)
        })
        .unwrap();
}

fn read_word(
    machine: &GbaMachine,
    address: u32,
) -> u32 {
    u32::from_le_bytes([
        machine.memory_map.read_u8(address).unwrap(),
        machine.memory_map.read_u8(address + 1).unwrap(),
        machine.memory_map.read_u8(address + 2).unwrap(),
        machine.memory_map.read_u8(address + 3).unwrap(),
    ])
}
