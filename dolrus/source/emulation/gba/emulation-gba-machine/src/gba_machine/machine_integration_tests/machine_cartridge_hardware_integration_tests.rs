use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;
use emulation_gba_cartridge::{GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT, GbaCartridgeSaveType};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use super::super::GbaMachine;
use super::machine_test_support::{build_test_cartridge_rom_with_fill_and_entry_branch, initialize_arm7tdmi_instruction_execution};
use crate::GbaCartridgeEepromCommandState;

#[test]
fn machine_cartridge_hardware_state_is_absent_without_a_loaded_cartridge() {
    let machine = GbaMachine::new().unwrap();

    assert_eq!(machine.cartridge_hardware_state().unwrap(), None);
}

#[test]
fn machine_cartridge_hardware_state_is_absent_for_plain_loaded_cartridges() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Sram))
        .unwrap();

    assert_eq!(machine.cartridge_hardware_state().unwrap(), None);
}

#[test]
fn machine_cartridge_hardware_state_reports_live_provisioned_cartridge_devices() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_rtc_backed_gpio(true).unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine.provision_cartridge_light_sensor(true).unwrap();
    machine.provision_cartridge_gyro_sensor(true).unwrap();
    machine.provision_cartridge_rumble(true).unwrap();
    machine.provision_cartridge_tilt_sensor(true).unwrap();
    machine.set_cartridge_light_sensor_luminance_level(3).unwrap();
    machine.set_cartridge_gyro_sensor_sample(0x0ABC).unwrap();
    machine
        .set_cartridge_tilt_sensor_sample_levels(0x0345, 0x0678)
        .unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine.set_cartridge_e_reader_scan_height(14).unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();

    assert!(cartridge_hardware_state.provisioned_rtc_gpio());
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert!(cartridge_hardware_state.provisioned_light_sensor());
    assert!(cartridge_hardware_state.provisioned_gyro_sensor());
    assert!(cartridge_hardware_state.provisioned_rumble());
    assert!(cartridge_hardware_state.provisioned_tilt_sensor());
    assert!(!cartridge_hardware_state.rumble_active());
    assert_eq!(cartridge_hardware_state.gpio_control(), Some(0));
    assert_eq!(cartridge_hardware_state.gpio_direction(), Some(0));
    assert_eq!(cartridge_hardware_state.gpio_data(), Some(0));
    assert_eq!(cartridge_hardware_state.light_sensor_luminance_level(), Some(3));
    assert_eq!(cartridge_hardware_state.gyro_sensor_sample(), Some(0x0ABC));
    assert_eq!(cartridge_hardware_state.tilt_sensor_sample_levels(), Some((0x0345, 0x0678)));
}

#[test]
fn machine_cartridge_hardware_state_reports_live_eeprom_state_for_eeprom_backed_cartridges() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    let eeprom_state = cartridge_hardware_state.eeprom_state().unwrap();

    assert_eq!(eeprom_state.command(), GbaCartridgeEepromCommandState::None);
    assert!(!eeprom_state.busy());
    assert_eq!(eeprom_state.storage_byte_count(), 0x0200);
}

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

    assert_eq!(machine.arm7tdmi_sequential_fetch_queue, Default::default());
    assert_eq!(machine.arm7tdmi_game_pak_prefetch_state, None);
    assert!(!machine.arm7tdmi_next_instruction_fetch_is_sequential);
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

    assert_eq!(machine.arm7tdmi_sequential_fetch_queue, Default::default());
    assert_eq!(machine.arm7tdmi_game_pak_prefetch_state, None);
    assert!(!machine.arm7tdmi_next_instruction_fetch_is_sequential);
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
            program_status_register.set_execution_mode(emulation_arm_core::ArmExecutionMode::Thumb);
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
            program_status_register.set_execution_mode(emulation_arm_core::ArmExecutionMode::Thumb);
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
fn machine_cartridge_hardware_state_reports_live_gpio_register_surface_and_preserves_it_across_rom_replacement() {
    let initial_rom = build_arm_execution_test_cartridge_rom(0xE3A0_0001, 0xE3A0_1002);
    let replacement_rom = build_arm_execution_test_cartridge_rom(0xE3A0_0007, 0xE3A0_1009);
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&initial_rom).unwrap();
    machine.provision_cartridge_rumble(true).unwrap();

    machine
        .memory_map
        .store(0x0800_00C8, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)
        .unwrap();
    machine
        .memory_map
        .store(0x0800_00C6, Arm7tdmiMemoryAccessWidth::Halfword, 0x0008)
        .unwrap();
    machine
        .memory_map
        .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0008)
        .unwrap();

    let pre_replacement_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert_eq!(pre_replacement_hardware_state.gpio_control(), Some(1));
    assert_eq!(pre_replacement_hardware_state.gpio_direction(), Some(8));
    assert_eq!(pre_replacement_hardware_state.gpio_data(), Some(8));

    machine
        .replace_cartridge_rom_bytes_preserving_hardware_state_for_testing(&replacement_rom)
        .unwrap();

    let post_replacement_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert_eq!(post_replacement_hardware_state.gpio_control(), Some(1));
    assert_eq!(post_replacement_hardware_state.gpio_direction(), Some(8));
    assert_eq!(post_replacement_hardware_state.gpio_data(), Some(8));
}

#[test]
fn reloading_a_cartridge_clears_machine_owned_game_pak_irq_state() {
    let initial_rom = build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E);
    let replacement_rom = build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0xFF, 0xEA00_0000);
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&initial_rom).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(4)
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(11));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(4));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine.load_cartridge_rom_bytes(&replacement_rom).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn disabling_e_reader_clears_machine_owned_game_pak_irq_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine.provision_cartridge_e_reader(false).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap_or_default();
    assert!(!cartridge_hardware_state.provisioned_e_reader());
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn resetting_e_reader_clears_machine_owned_game_pak_irq_state_without_dropping_hardware_state_visibility() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_height(14).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine.reset_cartridge_e_reader().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert!(!cartridge_hardware_state.e_reader_scan_enabled());
    assert_eq!(cartridge_hardware_state.e_reader_configured_scan_height(), 14);
    assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 1);
    assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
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
fn loading_e_reader_backed_save_bytes_clears_machine_owned_game_pak_irq_state_without_dropping_live_scan_visibility() {
    let mut machine = GbaMachine::new().unwrap();
    let replacement_cartridge_save_bytes = vec![0xFF; 0x0002_0000];
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_height(14).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine
        .load_cartridge_save_bytes(&replacement_cartridge_save_bytes)
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert!(cartridge_hardware_state.e_reader_scan_enabled());
    assert_eq!(cartridge_hardware_state.e_reader_configured_scan_height(), 14);
    assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 1);
    assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
    assert!(cartridge_hardware_state.e_reader_current_scanline_block_loaded());
}

#[test]
fn disabling_e_reader_scan_clears_machine_owned_game_pak_irq_state_without_dropping_scan_progress_visibility() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_height(14).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(false).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert!(!cartridge_hardware_state.e_reader_scan_enabled());
    assert_eq!(cartridge_hardware_state.e_reader_configured_scan_height(), 14);
    assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 1);
    assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
}

#[test]
fn changing_e_reader_scan_height_clears_machine_owned_game_pak_irq_state_without_dropping_visible_e_reader_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_height(14).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine.set_cartridge_e_reader_scan_height(28).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert!(!cartridge_hardware_state.e_reader_scan_enabled());
    assert_eq!(cartridge_hardware_state.e_reader_configured_scan_height(), 28);
    assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 1);
    assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
    assert!(cartridge_hardware_state.e_reader_current_scanline_block_loaded());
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
            program_status_register.set_execution_mode(emulation_arm_core::ArmExecutionMode::Thumb);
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
fn queueing_e_reader_scan_card_bytes_clears_machine_owned_game_pak_irq_state_without_dropping_live_scan_visibility() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_height(14).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x78, 0x9A, 0xBC])
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert!(cartridge_hardware_state.e_reader_scan_enabled());
    assert_eq!(cartridge_hardware_state.e_reader_configured_scan_height(), 14);
    assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 1);
    assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 1);
    assert!(cartridge_hardware_state.e_reader_current_scanline_block_loaded());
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

#[test]
fn reprovisioning_save_type_away_from_flash1m_clears_machine_owned_game_pak_irq_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());

    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Sram))
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.cartridge_provisioned_save_type().unwrap(), Some(GbaCartridgeSaveType::Sram));
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap_or_default();
    assert!(!cartridge_hardware_state.provisioned_e_reader());
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();
}

fn build_arm_execution_test_cartridge_rom(
    first_opcode_bits: u32,
    second_opcode_bits: u32,
) -> Vec<u8> {
    let mut rom_bytes = build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0xFF, first_opcode_bits);

    rom_bytes[0x0004..0x0008].copy_from_slice(&second_opcode_bits.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
    rom_bytes
}

fn assert_gpio_backed_peripheral_provisioning_flushes_stale_sequential_fetch_queue_entries(provision_peripheral: impl FnOnce(&mut GbaMachine)) {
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

    provision_peripheral(&mut machine);

    let second_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_instruction_step.instruction_address(), 0x0800_00C4);
    assert_eq!(second_instruction_step.opcode_bits(), 0x0000_0000);
}

fn build_e_reader_scan_card_bytes_from_arm_blocks(
    first_block_opcodes: [u32; 2],
    second_block_opcodes: [u32; 2],
) -> Vec<u8> {
    let mut scan_card_bytes = vec![0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT * 2];

    scan_card_bytes[0x0000..0x0004].copy_from_slice(&first_block_opcodes[0].to_le_bytes());
    scan_card_bytes[0x0004..0x0008].copy_from_slice(&first_block_opcodes[1].to_le_bytes());
    scan_card_bytes[GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT..GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 4]
        .copy_from_slice(&second_block_opcodes[0].to_le_bytes());
    scan_card_bytes[GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 4..GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 8]
        .copy_from_slice(&second_block_opcodes[1].to_le_bytes());

    scan_card_bytes
}

fn seed_machine_owned_game_pak_fetch_state(machine: &mut GbaMachine) {
    initialize_arm7tdmi_instruction_execution(machine, 0x0800_0000);

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(first_instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_ne!(machine.arm7tdmi_sequential_fetch_queue, Default::default());
    assert_eq!(machine.arm7tdmi_game_pak_prefetch_state, None);
    assert!(machine.arm7tdmi_next_instruction_fetch_is_sequential);
}

fn assert_machine_owned_game_pak_fetch_state_cleared(machine: &GbaMachine) {
    assert_eq!(machine.arm7tdmi_sequential_fetch_queue, Default::default());
    assert_eq!(machine.arm7tdmi_game_pak_prefetch_state, None);
    assert!(!machine.arm7tdmi_next_instruction_fetch_is_sequential);
}
