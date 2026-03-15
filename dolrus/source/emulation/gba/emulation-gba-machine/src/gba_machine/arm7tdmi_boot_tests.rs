use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};
use emulation_gba_input::GbaKey;

use super::GbaMachine;
use crate::GbaMachineBootPath;

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_EWRAM_MULTIBOOT_MARKER_ADDRESS: u32 = 0x0200_0030;
const GBA_PPU_HDRAW_CYCLE_COUNT: u32 = 1008;
const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
const GBA_SUPERVISOR_STACK_POINTER: u32 = 0x0300_7FE0;

#[test]
fn initializes_bios_boot_register_banks_with_mgba_reset_stack_pointers() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0xDEAD_BEEF)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_1234)
        })
        .unwrap();

    machine.initialize_bios_boot_state().unwrap();

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            assert_eq!(register_file.program_status_register().execution_mode(), ArmExecutionMode::Arm);
            assert_eq!(register_file.program_status_register().try_privilege_mode()?, ArmPrivilegeMode::System);
            assert_eq!(register_file.read_register(0)?, 0);
            assert_eq!(register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?, 0x0000_0008);
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, GBA_SYSTEM_STACK_POINTER);

            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, GBA_IRQ_STACK_POINTER);

            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, GBA_SUPERVISOR_STACK_POINTER);

            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, GBA_SYSTEM_STACK_POINTER);
            Ok(())
        })
        .unwrap();
}

#[test]
fn initializes_bios_boot_state_for_the_first_bios_instruction_fetch() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_0001u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    machine.initialize_bios_boot_state().unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0000_0000);
    assert_eq!(instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_000C
    );
}

#[test]
fn loaded_program_entry_prefers_bios_boot_and_resets_machine_owned_runtime_state() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_0001u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
        .unwrap();
    machine.press_key(GbaKey::A).unwrap();
    machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    let boot_path = machine.initialize_loaded_program_entry().unwrap();

    assert_eq!(boot_path, GbaMachineBootPath::Bios);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0008
    );
    assert_eq!(machine.visible_frame().captured_scanline_count(), 0);
    assert!(machine.completed_frame().is_none());
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.key_input(), 0x03FF);
            assert_eq!(register_bank.vertical_count(), 0x0000);
            assert_eq!(register_bank.post_boot_flag(), 0x00);
            Ok(())
        })
        .unwrap();

    let hblank_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(hblank_outcome.ppu_step_outcome().hblank_start_count(), 1);
}

#[test]
fn loaded_program_entry_uses_skip_bios_state_when_only_a_cartridge_is_loaded() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
        .unwrap();
    machine.step(37).unwrap();

    let boot_path = machine.initialize_loaded_program_entry().unwrap();

    assert_eq!(boot_path, GbaMachineBootPath::SkipBios);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0008
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.vertical_count(), 0x007E);
            assert_eq!(register_bank.post_boot_flag(), 0x01);
            Ok(())
        })
        .unwrap();

    let pre_hblank_outcome = machine.step(116).unwrap();
    let hblank_outcome = machine.step(1).unwrap();

    assert_eq!(pre_hblank_outcome.ppu_step_outcome().hblank_start_count(), 0);
    assert_eq!(hblank_outcome.ppu_step_outcome().hblank_start_count(), 1);
}

#[test]
fn loaded_program_entry_uses_the_multiboot_entry_address_when_no_bios_or_cartridge_is_loaded() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .memory_map
        .write_u8(GBA_EWRAM_MULTIBOOT_MARKER_ADDRESS, 0x01)
        .unwrap();

    let boot_path = machine.initialize_loaded_program_entry().unwrap();

    assert_eq!(boot_path, GbaMachineBootPath::SkipBios);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0200_00C8
    );
}

fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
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

fn compute_header_complement_check(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, header_byte| running_sum.wrapping_add(*header_byte));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}
