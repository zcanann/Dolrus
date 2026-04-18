use super::no_bios_hle_software_interrupt_test_support::*;
use emulation_gba_cartridge::GbaCartridgeSaveType;
use emulation_gba_input::GbaKey;

#[test]
fn arm_skip_bios_multiboot_without_a_staged_payload_uses_hle_no_op_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_MULTI_BOOT_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0xAAAA_AAAA)?;
            register_file.write_register(1, 0xBBBB_BBBB)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_MULTI_BOOT_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::MultiBoot)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0xAAAA_AAAA);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xBBBB_BBBB);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R1_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);
}

#[test]
fn arm_skip_bios_multiboot_with_a_staged_payload_restarts_the_multiboot_entry_and_resets_runtime_state() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_MULTI_BOOT_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .load_multiboot_payload_bytes(&0xE3A0_0001u32.to_le_bytes())
        .unwrap();
    machine.press_key(GbaKey::A).unwrap();
    machine.step(37).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0xAAAA_AAAA)?;
            register_file.write_register(1, 0xBBBB_BBBB)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_MULTI_BOOT_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::MultiBoot)
    );
    assert_eq!(machine.runtime_state().unwrap().current_instruction_address(), Some(0x0200_00C0));
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0200_00C8
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.key_input(), 0x03FF);
            assert_eq!(register_bank.vertical_count(), 0x007E);
            assert_eq!(register_bank.post_boot_flag(), 0x01);
            Ok(())
        })
        .unwrap();

    let multiboot_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(multiboot_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(multiboot_step.instruction_address(), 0x0200_00C0);
    assert_eq!(multiboot_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
}

#[test]
fn thumb_skip_bios_hard_reset_without_loaded_media_falls_back_to_hle_no_op_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0180;
    write_halfword(&mut machine, instruction_address, THUMB_HARD_RESET_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0x0102_0304)?;
            register_file.write_register(2, 0x2222_2222)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_HARD_RESET_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::HardReset)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0102_0304);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x2222_2222);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R4_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 6);
}

#[test]
fn thumb_skip_bios_hard_reset_restarts_the_loaded_cartridge_entry_and_resets_runtime_state() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0180;
    write_halfword(&mut machine, instruction_address, THUMB_HARD_RESET_OPCODE);
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
        .unwrap();
    machine.press_key(GbaKey::A).unwrap();
    machine.step(37).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0x0102_0304)?;
            register_file.write_register(2, 0x2222_2222)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_HARD_RESET_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::HardReset)
    );
    assert_eq!(machine.runtime_state().unwrap().current_instruction_address(), Some(0x0800_0000));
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
            assert_eq!(register_bank.key_input(), 0x03FF);
            assert_eq!(register_bank.vertical_count(), 0x007E);
            assert_eq!(register_bank.post_boot_flag(), 0x01);
            Ok(())
        })
        .unwrap();

    let reboot_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(reboot_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(reboot_step.instruction_address(), 0x0800_0000);
    assert_eq!(reboot_step.opcode_bits(), 0xEA00_002E);
}

#[test]
fn thumb_skip_bios_hard_reset_clears_volatile_cartridge_state_while_preserving_loaded_media() {
    const GBA_FLASH_SAVE_START_ADDRESS: u32 = 0x0E00_0000;
    const GBA_GPIO_DATA_ADDRESS: u32 = 0x0800_00C4;
    const GBA_GPIO_DIRECTION_ADDRESS: u32 = 0x0800_00C6;
    const GBA_GPIO_CONTROL_ADDRESS: u32 = 0x0800_00C8;

    let instruction_address = 0x0200_0180;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_002Eu32.to_le_bytes());
    rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");
    rom_bytes[0x0120..0x0128].copy_from_slice(b"SIIRTC_V");
    let mut cartridge_save_bytes = vec![0xFF; 0x0002_0000];
    cartridge_save_bytes[0x0000] = 0xA5;
    cartridge_save_bytes.extend_from_slice(&[0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x58]);
    cartridge_save_bytes.push(0x40);
    cartridge_save_bytes.extend_from_slice(&0u64.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, instruction_address, THUMB_HARD_RESET_OPCODE);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .load_cartridge_save_bytes(&cartridge_save_bytes)
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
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
    machine.set_cartridge_e_reader_scan_height(14).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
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
    let pre_reset_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(pre_reset_hardware_state.provisioned_rtc_gpio());
    assert!(pre_reset_hardware_state.provisioned_e_reader());
    assert!(pre_reset_hardware_state.provisioned_light_sensor());
    assert!(pre_reset_hardware_state.provisioned_gyro_sensor());
    assert!(pre_reset_hardware_state.provisioned_rumble());
    assert!(pre_reset_hardware_state.provisioned_tilt_sensor());
    assert!(pre_reset_hardware_state.rumble_active());
    assert!(pre_reset_hardware_state.e_reader_scan_enabled());
    assert_eq!(pre_reset_hardware_state.e_reader_activated_scan_card_count(), 1);
    assert_eq!(pre_reset_hardware_state.e_reader_queued_scan_card_count(), 0);
    assert_eq!(pre_reset_hardware_state.gpio_control(), Some(1));
    assert_eq!(pre_reset_hardware_state.gpio_direction(), Some(8));
    assert_eq!(pre_reset_hardware_state.gpio_data(), Some(8));
    assert_eq!(pre_reset_hardware_state.light_sensor_luminance_level(), Some(3));
    assert_eq!(pre_reset_hardware_state.gyro_sensor_sample(), Some(0x0ABC));
    assert_eq!(pre_reset_hardware_state.tilt_sensor_sample_levels(), Some((0x0345, 0x0678)));
    assert_eq!(pre_reset_hardware_state.rtc_control(), Some(0x40));
    assert_eq!(pre_reset_hardware_state.rtc_time_bytes(), Some([0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x58]));

    machine.press_key(GbaKey::A).unwrap();
    machine.step(37).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let post_reset_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();

    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::HardReset)
    );
    assert_eq!(machine.runtime_state().unwrap().current_instruction_address(), Some(0x0800_0000));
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
            assert_eq!(register_bank.key_input(), 0x03FF);
            assert_eq!(register_bank.vertical_count(), 0x007E);
            assert_eq!(register_bank.post_boot_flag(), 0x01);
            Ok(())
        })
        .unwrap();
    assert!(post_reset_hardware_state.provisioned_rtc_gpio());
    assert!(post_reset_hardware_state.provisioned_e_reader());
    assert!(post_reset_hardware_state.provisioned_light_sensor());
    assert!(post_reset_hardware_state.provisioned_gyro_sensor());
    assert!(post_reset_hardware_state.provisioned_rumble());
    assert!(post_reset_hardware_state.provisioned_tilt_sensor());
    assert!(!post_reset_hardware_state.rumble_active());
    assert!(!post_reset_hardware_state.e_reader_scan_enabled());
    assert_eq!(post_reset_hardware_state.e_reader_activated_scan_card_count(), 0);
    assert_eq!(post_reset_hardware_state.e_reader_queued_scan_card_count(), 1);
    assert_eq!(post_reset_hardware_state.gpio_control(), Some(0));
    assert_eq!(post_reset_hardware_state.gpio_direction(), Some(0));
    assert_eq!(post_reset_hardware_state.gpio_data(), Some(0));
    assert_eq!(post_reset_hardware_state.light_sensor_luminance_level(), Some(3));
    assert_eq!(post_reset_hardware_state.gyro_sensor_sample(), Some(0x0ABC));
    assert_eq!(post_reset_hardware_state.tilt_sensor_sample_levels(), Some((0x0345, 0x0678)));
    assert_eq!(post_reset_hardware_state.rtc_control(), Some(0x40));
    assert_eq!(post_reset_hardware_state.rtc_time_bytes(), Some([0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x58]));
    assert_eq!(
        machine
            .memory_map
            .load(GBA_FLASH_SAVE_START_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte)
            .unwrap(),
        0xA5
    );

    let reboot_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(reboot_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(reboot_step.instruction_address(), 0x0800_0000);
    assert_eq!(reboot_step.opcode_bits(), 0xEA00_002E);
}
