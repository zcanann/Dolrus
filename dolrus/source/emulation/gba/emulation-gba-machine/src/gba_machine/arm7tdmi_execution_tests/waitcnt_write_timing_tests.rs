use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_io::GBA_IO_REGISTER_WAITCNT_OFFSET;

use super::super::GbaMachine;
use super::execution_test_support::{build_test_cartridge_rom, execute_instruction_cycle_counts, write_word};

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS: u32 = 0x0200_0300;
const WAITCNT_DISABLE_VALUE: u16 = 0x0414;
const WAITCNT_PREFETCH_ENABLED_SLOW_VALUE: u16 = 0x4404;
const WAITCNT_PREFETCH_ENABLED_VALUE: u16 = 0x4414;

#[test]
fn arm_waitcnt_write_disabling_prefetch_discards_banked_future_rom_fetch_credit() {
    let disable_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_write_test_machine(WAITCNT_DISABLE_VALUE));
    let enabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_write_test_machine(WAITCNT_PREFETCH_ENABLED_VALUE));
    let machine = execute_machine_instructions(build_arm_waitcnt_prefetch_write_test_machine(WAITCNT_DISABLE_VALUE), 2);

    assert_eq!(disable_cycle_counts[0], 11);
    assert_eq!(enabled_cycle_counts[0], 11);
    assert_eq!(disable_cycle_counts[2], 4);
    assert_eq!(disable_cycle_counts[3], 4);
    assert_eq!(enabled_cycle_counts[2], 1);
    assert_eq!(enabled_cycle_counts[3], 1);
    assert_eq!(read_waitcnt(&machine), WAITCNT_DISABLE_VALUE);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_discards_banked_future_rom_fetch_credit() {
    let disable_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_write_test_machine(WAITCNT_DISABLE_VALUE));
    let enabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_write_test_machine(WAITCNT_PREFETCH_ENABLED_VALUE));
    let machine = execute_machine_instructions(build_thumb_waitcnt_prefetch_write_test_machine(WAITCNT_DISABLE_VALUE), 2);

    assert_eq!(disable_cycle_counts[0], 9);
    assert_eq!(enabled_cycle_counts[0], 9);
    assert_eq!(disable_cycle_counts[2], 2);
    assert_eq!(disable_cycle_counts[3], 2);
    assert_eq!(enabled_cycle_counts[2], 1);
    assert_eq!(enabled_cycle_counts[3], 1);
    assert_eq!(read_waitcnt(&machine), WAITCNT_DISABLE_VALUE);
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate_slows_later_rom_fetches() {
    let slow_cycle_counts = execute_instruction_cycle_counts::<8>(build_arm_waitcnt_prefetch_write_test_machine(WAITCNT_PREFETCH_ENABLED_SLOW_VALUE));
    let fast_cycle_counts = execute_instruction_cycle_counts::<8>(build_arm_waitcnt_prefetch_write_test_machine(WAITCNT_PREFETCH_ENABLED_VALUE));
    let machine = execute_machine_instructions(build_arm_waitcnt_prefetch_write_test_machine(WAITCNT_PREFETCH_ENABLED_SLOW_VALUE), 2);

    assert_eq!(slow_cycle_counts[0], 11);
    assert_eq!(fast_cycle_counts[0], 11);
    assert_eq!(slow_cycle_counts[1], fast_cycle_counts[1]);
    assert!(slow_cycle_counts[4..].iter().sum::<u32>() > fast_cycle_counts[4..].iter().sum::<u32>());
    assert!(slow_cycle_counts[7] > fast_cycle_counts[7]);
    assert_eq!(read_waitcnt(&machine), WAITCNT_PREFETCH_ENABLED_SLOW_VALUE);
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate_slows_later_rom_fetches() {
    let slow_cycle_counts =
        execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_control_transfer_test_machine(WAITCNT_PREFETCH_ENABLED_SLOW_VALUE));
    let fast_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_control_transfer_test_machine(WAITCNT_PREFETCH_ENABLED_VALUE));
    let machine = execute_machine_instructions(
        build_thumb_waitcnt_prefetch_control_transfer_test_machine(WAITCNT_PREFETCH_ENABLED_SLOW_VALUE),
        2,
    );

    assert_eq!(slow_cycle_counts[0], 9);
    assert_eq!(fast_cycle_counts[0], 9);
    assert_eq!(slow_cycle_counts[1], fast_cycle_counts[1]);
    assert!(slow_cycle_counts[2] > fast_cycle_counts[2]);
    assert_eq!(read_waitcnt(&machine), WAITCNT_PREFETCH_ENABLED_SLOW_VALUE);
}

fn build_arm_waitcnt_prefetch_write_test_machine(written_waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE590_1000u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE1C2_30B0u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    rom_bytes[0x000C..0x0010].copy_from_slice(&0xE3A0_5005u32.to_le_bytes());
    rom_bytes[0x0010..0x0014].copy_from_slice(&0xE3A0_6006u32.to_le_bytes());
    rom_bytes[0x0014..0x0018].copy_from_slice(&0xE3A0_7007u32.to_le_bytes());
    rom_bytes[0x0018..0x001C].copy_from_slice(&0xE3A0_0008u32.to_le_bytes());
    rom_bytes[0x001C..0x0020].copy_from_slice(&0xE3A0_1009u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, 0xCAFE_BABE);
    write_waitcnt(&mut machine, WAITCNT_PREFETCH_ENABLED_VALUE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(2, waitcnt_address)?;
            register_file.write_register(3, u32::from(written_waitcnt))?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_thumb_waitcnt_prefetch_write_test_machine(written_waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0002].copy_from_slice(&0x6801u16.to_le_bytes());
    rom_bytes[0x0002..0x0004].copy_from_slice(&0x801Au16.to_le_bytes());
    rom_bytes[0x0004..0x0006].copy_from_slice(&0x2404u16.to_le_bytes());
    rom_bytes[0x0006..0x0008].copy_from_slice(&0x2505u16.to_le_bytes());
    rom_bytes[0x0008..0x000A].copy_from_slice(&0x2606u16.to_le_bytes());
    rom_bytes[0x000A..0x000C].copy_from_slice(&0x2707u16.to_le_bytes());
    rom_bytes[0x000C..0x000E].copy_from_slice(&0x2008u16.to_le_bytes());
    rom_bytes[0x000E..0x0010].copy_from_slice(&0x2109u16.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, 0xCAFE_BABE);
    write_waitcnt(&mut machine, WAITCNT_PREFETCH_ENABLED_VALUE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(2, u32::from(written_waitcnt))?;
            register_file.write_register(3, waitcnt_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

fn build_thumb_waitcnt_prefetch_control_transfer_test_machine(written_waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0002].copy_from_slice(&0x6801u16.to_le_bytes());
    rom_bytes[0x0002..0x0004].copy_from_slice(&0x801Au16.to_le_bytes());
    rom_bytes[0x0004..0x0006].copy_from_slice(&0xE004u16.to_le_bytes());
    rom_bytes[0x0010..0x0012].copy_from_slice(&0x2404u16.to_le_bytes());
    rom_bytes[0x0012..0x0014].copy_from_slice(&0x2505u16.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, 0xCAFE_BABE);
    write_waitcnt(&mut machine, WAITCNT_PREFETCH_ENABLED_VALUE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(2, u32::from(written_waitcnt))?;
            register_file.write_register(3, waitcnt_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

fn execute_machine_instructions(
    mut machine: GbaMachine,
    instruction_count: u32,
) -> GbaMachine {
    for _instruction_index in 0..instruction_count {
        machine.execute_next_arm7tdmi_instruction().unwrap();
    }

    machine
}

fn write_waitcnt(
    machine: &mut GbaMachine,
    waitcnt: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt))
        .unwrap();
}

fn read_waitcnt(machine: &GbaMachine) -> u16 {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| register_bank.read_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET)))
        .unwrap()
}
