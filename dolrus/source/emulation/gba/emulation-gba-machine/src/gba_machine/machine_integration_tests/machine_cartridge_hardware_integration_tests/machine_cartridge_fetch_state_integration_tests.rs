use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_cartridge::GbaCartridgeSaveType;

use super::super::machine_test_support::{build_test_cartridge_rom_with_fill_and_entry_branch, initialize_arm7tdmi_instruction_execution};
use super::machine_cartridge_hardware_test_support::{
    assert_gpio_backed_peripheral_provisioning_flushes_stale_sequential_fetch_queue_entries, assert_machine_owned_game_pak_fetch_state_cleared,
    build_arm_execution_test_cartridge_rom, build_e_reader_scan_card_bytes_from_arm_blocks, seed_machine_owned_game_pak_fetch_state,
};
use crate::GbaMachine;

#[test]
fn provisioning_save_type_clears_machine_owned_game_pak_fetch_state() {
    let initial_rom = build_arm_execution_test_cartridge_rom(0xE3A0_0001, 0xE3A0_1002);
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&initial_rom).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, 0x0800_0000);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(first_instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_ne!(machine.arm7tdmi_sequential_fetch_queue, Default::default());
    assert!(machine.arm7tdmi_next_instruction_fetch_is_sequential);

    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Sram))
        .unwrap();

    assert_machine_owned_game_pak_fetch_state_cleared(&machine);
}

#[test]
fn provisioning_e_reader_clears_machine_owned_game_pak_fetch_state() {
    let initial_rom = build_arm_execution_test_cartridge_rom(0xE3A0_0001, 0xE3A0_1002);
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&initial_rom).unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, 0x0800_0000);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(first_instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_ne!(machine.arm7tdmi_sequential_fetch_queue, Default::default());
    assert!(machine.arm7tdmi_next_instruction_fetch_is_sequential);

    machine.provision_cartridge_e_reader(true).unwrap();

    assert_machine_owned_game_pak_fetch_state_cleared(&machine);
}

#[test]
fn provisioning_gpio_backed_rumble_flushes_stale_sequential_fetch_queue_entries() {
    let mut rom_bytes = build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0xFF, 0xEA00_0000);
    rom_bytes[0x00C0..0x00C4].copy_from_slice(&0xE3A0_0001u32.to_le_bytes());
    rom_bytes[0x00C4..0x00C8].copy_from_slice(&0xE3A0_1002u32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, 0x0800_00C0);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x0800_00C0);
    assert_eq!(first_instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_00CC
    );

    machine.provision_cartridge_rumble(true).unwrap();

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), 0x0800_00C4);
    assert_eq!(second_instruction_step.opcode_bits(), 0x0000_0000);
}

#[test]
fn provisioning_rtc_backed_gpio_flushes_stale_sequential_fetch_queue_entries() {
    assert_gpio_backed_peripheral_provisioning_flushes_stale_sequential_fetch_queue_entries(|machine| {
        machine.provision_cartridge_rtc_backed_gpio(true).unwrap();
    });
}

#[test]
fn provisioning_light_sensor_flushes_stale_sequential_fetch_queue_entries() {
    assert_gpio_backed_peripheral_provisioning_flushes_stale_sequential_fetch_queue_entries(|machine| {
        machine.provision_cartridge_light_sensor(true).unwrap();
    });
}

#[test]
fn provisioning_gyro_sensor_flushes_stale_sequential_fetch_queue_entries() {
    assert_gpio_backed_peripheral_provisioning_flushes_stale_sequential_fetch_queue_entries(|machine| {
        machine.provision_cartridge_gyro_sensor(true).unwrap();
    });
}

#[test]
fn provisioning_tilt_sensor_flushes_stale_sequential_fetch_queue_entries() {
    let mut rom_bytes = build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0xFF, 0xEA00_0000);
    rom_bytes[0x81FC..0x8200].copy_from_slice(&0xE3A0_0001u32.to_le_bytes());
    rom_bytes[0x8200..0x8204].copy_from_slice(&0xE3A0_1002u32.to_le_bytes());
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, 0x0800_81FC);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x0800_81FC);
    assert_eq!(first_instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_8208
    );

    machine.provision_cartridge_tilt_sensor(true).unwrap();

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), 0x0800_8200);
    assert_eq!(second_instruction_step.opcode_bits(), 0xE3A0_10FF);
}

#[test]
fn updating_light_sensor_luminance_clears_machine_owned_game_pak_fetch_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_arm_execution_test_cartridge_rom(0xE3A0_0001, 0xE3A0_1002))
        .unwrap();
    machine.provision_cartridge_light_sensor(true).unwrap();
    seed_machine_owned_game_pak_fetch_state(&mut machine);

    machine.set_cartridge_light_sensor_luminance_level(3).unwrap();

    assert_machine_owned_game_pak_fetch_state_cleared(&machine);
}

#[test]
fn updating_gyro_sensor_sample_clears_machine_owned_game_pak_fetch_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_arm_execution_test_cartridge_rom(0xE3A0_0001, 0xE3A0_1002))
        .unwrap();
    machine.provision_cartridge_gyro_sensor(true).unwrap();
    seed_machine_owned_game_pak_fetch_state(&mut machine);

    machine.set_cartridge_gyro_sensor_sample(0x0ABC).unwrap();

    assert_machine_owned_game_pak_fetch_state_cleared(&machine);
}

#[test]
fn updating_tilt_sensor_sample_levels_clears_machine_owned_game_pak_fetch_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_arm_execution_test_cartridge_rom(0xE3A0_0001, 0xE3A0_1002))
        .unwrap();
    machine.provision_cartridge_tilt_sensor(true).unwrap();
    seed_machine_owned_game_pak_fetch_state(&mut machine);

    machine
        .set_cartridge_tilt_sensor_sample_levels(0x0345, 0x0678)
        .unwrap();

    assert_machine_owned_game_pak_fetch_state_cleared(&machine);
}

#[test]
fn machine_step_clears_stale_game_pak_fetch_state_when_eeprom_busy_visibility_settles() {
    let mut rom_bytes = build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0xFF, 0xEA00_0000);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .force_cartridge_eeprom_settle_remaining_cycles_for_testing(1)
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0D00_0004)
        })
        .unwrap();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x0D00_0000);
    assert_eq!(first_instruction_step.opcode_bits(), 0x0000);
    assert_ne!(machine.arm7tdmi_sequential_fetch_queue, Default::default());
    assert!(machine.arm7tdmi_next_instruction_fetch_is_sequential);

    machine.arm7tdmi_execution_enabled = false;
    machine.step(1).unwrap();

    assert_machine_owned_game_pak_fetch_state_cleared(&machine);

    machine.arm7tdmi_execution_enabled = true;
    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), 0x0D00_0002);
    assert_eq!(second_instruction_step.opcode_bits(), 0x0001);
}

#[test]
fn loading_eeprom_save_bytes_flushes_stale_sequential_fetch_queue_entries() {
    let mut rom_bytes = build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0xFF, 0xEA00_0000);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .load_cartridge_save_bytes(&vec![0xFF; 0x0000_0200])
        .unwrap();
    machine
        .force_cartridge_eeprom_settle_remaining_cycles_for_testing(1)
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0D00_0004)
        })
        .unwrap();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x0D00_0000);
    assert_eq!(first_instruction_step.opcode_bits(), 0x0000);
    assert_ne!(machine.arm7tdmi_sequential_fetch_queue, Default::default());
    assert!(machine.arm7tdmi_next_instruction_fetch_is_sequential);

    machine
        .load_cartridge_save_bytes(&vec![0x00; 0x0000_0200])
        .unwrap();

    assert_machine_owned_game_pak_fetch_state_cleared(&machine);

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), 0x0D00_0002);
    assert_eq!(second_instruction_step.opcode_bits(), 0x0001);
}

#[test]
fn replacing_cartridge_rom_bytes_flushes_stale_sequential_fetch_queue_entries() {
    let initial_rom = build_arm_execution_test_cartridge_rom(0xE3A0_0001, 0xE3A0_1002);
    let replacement_rom = build_arm_execution_test_cartridge_rom(0xE3A0_0007, 0xE3A0_1009);
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&initial_rom).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, 0x0800_0000);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(first_instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    machine
        .replace_cartridge_rom_bytes_preserving_hardware_state_for_testing(&replacement_rom)
        .unwrap();

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), 0x0800_0004);
    assert_eq!(second_instruction_step.opcode_bits(), 0xE3A0_1009);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 9);
}

#[test]
fn resetting_e_reader_flushes_stale_sequential_fetch_queue_entries() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0xFF, 0xEA00_0000))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&build_e_reader_scan_card_bytes_from_arm_blocks(
            [0xE3A0_0001, 0xE3A0_1002],
            [0xE3A0_0007, 0xE3A0_1009],
        ))
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, 0x08FC_0000);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x08FC_0000);
    assert_eq!(first_instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x08FC_000C
    );

    machine.reset_cartridge_e_reader().unwrap();

    assert_machine_owned_game_pak_fetch_state_cleared(&machine);

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), 0x08FC_0004);
    assert_eq!(second_instruction_step.opcode_bits(), 0x0000_0000);
}

#[test]
fn changing_e_reader_scan_height_flushes_stale_sequential_fetch_queue_entries_for_save_window_control_bytes() {
    let mut machine = GbaMachine::new().unwrap();
    let mut save_bytes = vec![0xFF; 0x0002_0000];
    save_bytes[0x0000_FFAE] = 0x00;
    save_bytes[0x0000_FFAF] = 0xBF;
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine.load_cartridge_save_bytes(&save_bytes).unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    let initial_control_halfword = machine
        .memory_map
        .load(0x0E00_FFB0, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    machine.arm7tdmi_execution_enabled = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0E00_FFB2)
        })
        .unwrap();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x0E00_FFAE);
    assert_ne!(machine.arm7tdmi_sequential_fetch_queue, Default::default());
    assert!(machine.arm7tdmi_next_instruction_fetch_is_sequential);

    machine.set_cartridge_e_reader_scan_height(28).unwrap();

    let updated_control_halfword = machine
        .memory_map
        .load(0x0E00_FFB0, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();

    assert_ne!(updated_control_halfword, initial_control_halfword);
    assert_machine_owned_game_pak_fetch_state_cleared(&machine);

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), 0x0E00_FFB0);
    assert_eq!(second_instruction_step.opcode_bits(), updated_control_halfword);
}

#[test]
fn advancing_e_reader_scanline_flushes_stale_sequential_fetch_queue_entries() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0xFF, 0xEA00_0000))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&build_e_reader_scan_card_bytes_from_arm_blocks(
            [0xE3A0_0001, 0xE3A0_1002],
            [0xE3A0_0007, 0xE3A0_1009],
        ))
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, 0x08FC_0000);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x08FC_0000);
    assert_eq!(first_instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x08FC_000C
    );

    machine.advance_cartridge_e_reader_scanline().unwrap();

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), 0x08FC_0004);
    assert_eq!(second_instruction_step.opcode_bits(), 0xE3A0_1009);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 9);
}
