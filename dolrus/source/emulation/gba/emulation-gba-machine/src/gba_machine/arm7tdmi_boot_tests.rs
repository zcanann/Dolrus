use std::mem::size_of;

use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};
use emulation_gba_cartridge::GbaCartridgeSaveType;
use emulation_gba_input::GbaKey;

use super::GbaMachine;
use crate::GbaMachineBootPath;

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_MULTIBOOT_ENTRY_ADDRESS: u32 = 0x0200_00C0;
const GBA_PPU_HDRAW_CYCLE_COUNT: u32 = 1008;
const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
const GBA_SUPERVISOR_STACK_POINTER: u32 = 0x0300_7FE0;
const GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS: u32 = 0x03FF_FFF8;
const GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS: u32 = 0x03FF_FFFC;
const GBA_FLASH_SAVE_START_ADDRESS: u32 = 0x0E00_0000;
const GBA_FLASH_COMMAND_ADDRESS_HI: u32 = GBA_FLASH_SAVE_START_ADDRESS + 0x5555;
const GBA_FLASH_COMMAND_ADDRESS_LO: u32 = GBA_FLASH_SAVE_START_ADDRESS + 0x2AAA;
const GBA_GPIO_DATA_ADDRESS: u32 = 0x0800_00C4;
const GBA_GPIO_DIRECTION_ADDRESS: u32 = 0x0800_00C6;
const GBA_GPIO_CONTROL_ADDRESS: u32 = 0x0800_00C8;

#[test]
fn gba_machine_keeps_large_frame_buffers_off_the_stack() {
    assert!(size_of::<GbaMachine>() < 65_536);
}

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
fn loaded_program_entry_prefers_bios_boot_over_a_staged_multiboot_payload() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&0xE3A0_0001u32.to_le_bytes());
    let multiboot_payload_bytes = 0xE3A0_0002u32.to_le_bytes();
    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    machine
        .load_multiboot_payload_bytes(&multiboot_payload_bytes)
        .unwrap();

    let boot_path = machine.initialize_loaded_program_entry().unwrap();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(boot_path, GbaMachineBootPath::Bios);
    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0000_0000);
    assert_eq!(instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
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
fn loaded_program_entry_clears_no_bios_irq_scratch_words_for_skip_bios_boot() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
        .unwrap();
    machine
        .memory_map
        .store(GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xA5A5_5A5A)
        .unwrap();
    machine
        .memory_map
        .store(GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0x0300_0710)
        .unwrap();

    machine.initialize_loaded_program_entry().unwrap();

    assert_eq!(
        machine
            .memory_map
            .load(GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0
    );
    assert_eq!(
        machine
            .memory_map
            .load(GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0
    );
}

#[test]
fn loaded_program_entry_records_no_bios_irq_scratch_word_clears_in_execution_diagnostics() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
        .unwrap();

    machine.initialize_loaded_program_entry().unwrap();

    let formatted_history = machine
        .arm7tdmi_execution_diagnostics
        .format_recent_work_ram_writes_for_error();

    assert!(formatted_history.contains("Machine no-BIOS IRQ scratch-word clear: store32 0x03FFFFF8 (iwram=0x03007FF8) <- 0x00000000"));
    assert!(formatted_history.contains("Machine no-BIOS IRQ scratch-word clear: store32 0x03FFFFFC (iwram=0x03007FFC) <- 0x00000000"));
}

#[test]
fn loaded_program_entry_prefers_skip_bios_cartridge_boot_over_a_staged_multiboot_payload() {
    let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
        .unwrap();
    machine
        .load_multiboot_payload_bytes(&multiboot_payload_bytes)
        .unwrap();

    let boot_path = machine.initialize_loaded_program_entry().unwrap();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(boot_path, GbaMachineBootPath::SkipBios);
    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), 0xEA00_002E);
}

#[test]
fn loaded_program_entry_resets_volatile_cartridge_hardware_state_while_preserving_media() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine.provision_cartridge_rumble(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    program_flash_byte(&mut machine, 0x0000, 0xA5);
    switch_flash_bank(&mut machine, 1);
    program_flash_byte(&mut machine, 0x0000, 0x3C);
    enter_flash_command_mode(&mut machine, 0x90);

    machine
        .memory_map
        .store(GBA_GPIO_CONTROL_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x01)
        .unwrap();
    machine
        .memory_map
        .store(GBA_GPIO_DIRECTION_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x08)
        .unwrap();
    machine
        .memory_map
        .store(GBA_GPIO_DATA_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x08)
        .unwrap();
    let pre_boot_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(pre_boot_hardware_state.rumble_active());

    let boot_path = machine.initialize_loaded_program_entry().unwrap();
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();

    assert_eq!(boot_path, GbaMachineBootPath::SkipBios);
    assert!(!cartridge_hardware_state.rumble_active());
    assert!(!cartridge_hardware_state.e_reader_scan_enabled());
    assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 1);
    assert_eq!(
        machine
            .memory_map
            .load(GBA_FLASH_SAVE_START_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte)
            .unwrap(),
        0xA5
    );
}

#[test]
fn loaded_program_entry_uses_the_multiboot_entry_address_when_an_explicit_payload_is_staged() {
    let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_multiboot_payload_bytes(&multiboot_payload_bytes)
        .unwrap();
    machine.step(37).unwrap();

    let boot_path = machine.initialize_loaded_program_entry().unwrap();

    assert_eq!(boot_path, GbaMachineBootPath::Multiboot);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        GBA_MULTIBOOT_ENTRY_ADDRESS + 0x8
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.vertical_count(), 0x007E);
            assert_eq!(register_bank.post_boot_flag(), 0x01);
            Ok(())
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), GBA_MULTIBOOT_ENTRY_ADDRESS);
    assert_eq!(instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
}

#[test]
fn loaded_program_entry_clears_no_bios_irq_scratch_words_for_multiboot_boot() {
    let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_multiboot_payload_bytes(&multiboot_payload_bytes)
        .unwrap();
    machine
        .memory_map
        .store(GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0xA5A5_5A5A)
        .unwrap();
    machine
        .memory_map
        .store(GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0x0300_0710)
        .unwrap();

    machine.initialize_loaded_program_entry().unwrap();

    assert_eq!(
        machine
            .memory_map
            .load(GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0
    );
    assert_eq!(
        machine
            .memory_map
            .load(GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0
    );
}

#[test]
fn machine_step_executes_loaded_multiboot_instructions_once_the_program_entry_is_initialized() {
    let multiboot_payload_bytes = build_test_arm_data_processing_multiboot_payload();
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_multiboot_payload_bytes(&multiboot_payload_bytes)
        .unwrap();
    machine.initialize_loaded_program_entry().unwrap();

    let executed_instruction_count = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 2);

    assert_eq!(executed_instruction_count, 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 3);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        GBA_MULTIBOOT_ENTRY_ADDRESS + 0x10
    );
}

#[test]
fn machine_step_leaves_blank_machine_arm7tdmi_state_idle_until_a_program_entry_is_initialized() {
    let mut machine = GbaMachine::new().unwrap();

    let step_outcome = machine.step(8).unwrap();

    assert_eq!(step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0
    );
}

#[test]
fn rejects_multiboot_payloads_that_do_not_fit_in_ewram() {
    let oversized_payload_bytes = vec![0x00; 0x0004_0000 - 0x0000_00C0 + 1];
    let mut machine = GbaMachine::new().unwrap();

    let load_error = machine
        .load_multiboot_payload_bytes(&oversized_payload_bytes)
        .unwrap_err();

    assert_eq!(
        load_error.message(),
        "gba multiboot payload length 261953 exceeds the EWRAM staging capacity 261952"
    );
}

#[test]
fn loaded_program_entry_rejects_startup_without_loaded_bios_cartridge_or_multiboot_media() {
    let mut machine = GbaMachine::new().unwrap();

    let boot_error = machine.initialize_loaded_program_entry().unwrap_err();

    assert_eq!(
        boot_error.message(),
        "gba machine cannot initialize a program entry without loaded BIOS firmware, cartridge ROM, or multiboot payload"
    );
}

fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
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

fn build_test_arm_data_processing_multiboot_payload() -> Vec<u8> {
    [0xE3A0_0001u32, 0xE280_0002]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect()
}

fn compute_header_complement_check(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, header_byte| running_sum.wrapping_add(*header_byte));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}

fn enter_flash_command_mode(
    machine: &mut GbaMachine,
    command: u8,
) {
    machine
        .memory_map
        .store(GBA_FLASH_COMMAND_ADDRESS_HI, Arm7tdmiMemoryAccessWidth::Byte, 0xAA)
        .unwrap();
    machine
        .memory_map
        .store(GBA_FLASH_COMMAND_ADDRESS_LO, Arm7tdmiMemoryAccessWidth::Byte, 0x55)
        .unwrap();
    machine
        .memory_map
        .store(GBA_FLASH_COMMAND_ADDRESS_HI, Arm7tdmiMemoryAccessWidth::Byte, u32::from(command))
        .unwrap();
}

fn program_flash_byte(
    machine: &mut GbaMachine,
    address_in_bank: u32,
    value: u8,
) {
    enter_flash_command_mode(machine, 0xA0);
    machine
        .memory_map
        .store(
            GBA_FLASH_SAVE_START_ADDRESS + address_in_bank,
            Arm7tdmiMemoryAccessWidth::Byte,
            u32::from(value),
        )
        .unwrap();
}

fn switch_flash_bank(
    machine: &mut GbaMachine,
    bank_index: u8,
) {
    enter_flash_command_mode(machine, 0xB0);
    machine
        .memory_map
        .store(GBA_FLASH_SAVE_START_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, u32::from(bank_index))
        .unwrap();
}

fn step_machine_until_executed_arm7tdmi_instruction_count(
    machine: &mut GbaMachine,
    target_instruction_count: u32,
) -> u32 {
    let mut executed_instruction_count = 0u32;

    for _step_index in 0..128 {
        if executed_instruction_count >= target_instruction_count {
            break;
        }

        let step_outcome = machine.step(1).unwrap();
        executed_instruction_count += step_outcome.executed_arm7tdmi_instruction_count();
    }

    assert_eq!(executed_instruction_count, target_instruction_count);
    executed_instruction_count
}
