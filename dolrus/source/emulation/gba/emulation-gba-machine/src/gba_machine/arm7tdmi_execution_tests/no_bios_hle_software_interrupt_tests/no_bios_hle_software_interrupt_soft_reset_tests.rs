use super::no_bios_hle_software_interrupt_test_support::*;
use emulation_gba_cartridge::GbaCartridgeSaveType;

const GBA_SOFT_RESET_REENTRY_FLAG_ADDRESS: u32 = 0x03FF_FFFA;

#[test]
fn thumb_soft_reset_uses_hle_and_restarts_at_rom_entry_with_fresh_system_state() {
    let instruction_address = 0x0200_0120;
    let mut machine = GbaMachine::new().unwrap();

    write_halfword(&mut machine, instruction_address, THUMB_SOFT_RESET_OPCODE);
    machine.memory_map.write_u8(0x0300_7E00, 0xAA).unwrap();
    machine.memory_map.write_u8(0x0300_7FFF, 0xBB).unwrap();
    machine
        .memory_map
        .write_u8(GBA_SOFT_RESET_REENTRY_FLAG_ADDRESS, 0)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            program_status_register.set_irq_disabled(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0x1111_1111)?;
            register_file.write_register(1, 0x2222_2222)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, 0xDEAD_BEEF)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7555)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_SOFT_RESET_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::SoftReset)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Arm
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
    assert!(
        !machine
            .arm7tdmi_register_file()
            .program_status_register()
            .irq_disabled()
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0008
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0000
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7F00
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0);
    assert_eq!(machine.memory_map.read_u8(0x0300_7E00).unwrap(), 0);
    assert_eq!(machine.memory_map.read_u8(0x0300_7FFF).unwrap(), 0);

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, 0x0300_7FA0);
            assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX)?, 0);
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, 0x0300_7FE0);
            assert_eq!(register_file.read_register(ARM_LINK_REGISTER_INDEX)?, 0);
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();
}

#[test]
fn arm_soft_reset_uses_the_reentry_flag_before_clearing_it() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_SOFT_RESET_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.memory_map.write_u8(0x0300_7E10, 0xCC).unwrap();
    machine
        .memory_map
        .write_u8(GBA_SOFT_RESET_REENTRY_FLAG_ADDRESS, 0x5A)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(3, 0x3333_3333)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_SOFT_RESET_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::SoftReset)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0200_0008
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0200_0000
    );
    assert_eq!(machine.memory_map.read_u8(0x0300_7E10).unwrap(), 0);
    assert_eq!(
        machine
            .memory_map
            .read_u8(GBA_SOFT_RESET_REENTRY_FLAG_ADDRESS)
            .unwrap(),
        0
    );
}

#[test]
fn arm_soft_reset_preserves_loaded_media_and_live_cartridge_hardware_state() {
    const GBA_FLASH_SAVE_START_ADDRESS: u32 = 0x0E00_0000;
    const GBA_GPIO_DATA_ADDRESS: u32 = 0x0800_00C4;
    const GBA_GPIO_DIRECTION_ADDRESS: u32 = 0x0800_00C6;
    const GBA_GPIO_CONTROL_ADDRESS: u32 = 0x0800_00C8;

    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_SOFT_RESET_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");
    rom_bytes[0x0120..0x0128].copy_from_slice(b"SIIRTC_V");
    let mut cartridge_save_bytes = vec![0xFF; 0x0002_0000];
    cartridge_save_bytes[0x0000] = 0xA5;
    cartridge_save_bytes.extend_from_slice(&[0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x58]);
    cartridge_save_bytes.push(0x40);
    cartridge_save_bytes.extend_from_slice(&0u64.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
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
    machine.memory_map.write_u8(0x0300_7E10, 0xCC).unwrap();
    machine
        .memory_map
        .write_u8(GBA_SOFT_RESET_REENTRY_FLAG_ADDRESS, 0x5A)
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
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008))
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let post_reset_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_SOFT_RESET_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::SoftReset)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0200_0008
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0200_0000
    );
    assert_eq!(machine.memory_map.read_u8(0x0300_7E10).unwrap(), 0);
    assert_eq!(
        machine
            .memory_map
            .read_u8(GBA_SOFT_RESET_REENTRY_FLAG_ADDRESS)
            .unwrap(),
        0
    );
    assert!(post_reset_hardware_state.provisioned_rtc_gpio());
    assert!(post_reset_hardware_state.provisioned_e_reader());
    assert!(post_reset_hardware_state.provisioned_light_sensor());
    assert!(post_reset_hardware_state.provisioned_gyro_sensor());
    assert!(post_reset_hardware_state.provisioned_rumble());
    assert!(post_reset_hardware_state.provisioned_tilt_sensor());
    assert!(post_reset_hardware_state.rumble_active());
    assert!(post_reset_hardware_state.e_reader_scan_enabled());
    assert_eq!(post_reset_hardware_state.e_reader_activated_scan_card_count(), 1);
    assert_eq!(post_reset_hardware_state.e_reader_queued_scan_card_count(), 0);
    assert_eq!(post_reset_hardware_state.gpio_control(), Some(1));
    assert_eq!(post_reset_hardware_state.gpio_direction(), Some(8));
    assert_eq!(post_reset_hardware_state.gpio_data(), Some(8));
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
}

#[test]
fn thumb_soft_reset_instruction_step_includes_iwram_clear_and_reentry_probe_cycles() {
    let instruction_address = 0x0200_0120;
    let mut machine = GbaMachine::new().unwrap();

    write_halfword(&mut machine, instruction_address, THUMB_SOFT_RESET_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 271);
}

#[test]
fn arm_soft_reset_instruction_step_includes_iwram_clear_and_reentry_probe_cycles() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_SOFT_RESET_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008))
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 286);
}
