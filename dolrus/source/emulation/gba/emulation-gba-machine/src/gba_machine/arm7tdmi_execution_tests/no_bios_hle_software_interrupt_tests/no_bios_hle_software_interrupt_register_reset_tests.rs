use super::no_bios_hle_software_interrupt_test_support::*;
use emulation_gba_cartridge::GbaCartridgeSaveType;
use emulation_gba_io::{GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis, GbaAffineBackgroundReferenceHalfword};
use emulation_gba_ppu::GbaPpuColor;

const GBA_PPU_HDRAW_CYCLE_COUNT: u32 = 1008;
const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;

#[test]
fn arm_skip_bios_register_ram_reset_uses_hle_and_falls_through_to_the_next_rom_instruction() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_REGISTER_RAM_RESET_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, 0x0200_0100, 0xAABB_CCDD);
    write_word(&mut machine, 0x0300_0100, 0x1122_3344);
    write_word(&mut machine, 0x0500_0000, 0x5566_7788);
    write_word(&mut machine, 0x0600_0000, 0x99AA_BBCC);
    write_word(&mut machine, 0x0700_0000, 0xDDEE_FF11);
    machine.memory_map.write_u8(0x0300_7E00, 0x5A).unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(6);
    machine.active_game_pak_irq_entry_delay_cycles = Some(2);
    machine.pending_game_pak_irq_entry_delay_cycles = Some(4);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET), 0x1234)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_RCNT_OFFSET), 0x5678)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET), 0x0038)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0080)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET), 0x0345)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), 0xFFFF)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), 0x0001)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), 0x0001)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0x0001)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0xFF)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_REGISTER_RAM_RESET_OPCODE);
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags: 0xFF })
    ));
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );
    assert_eq!(machine.memory_map.read_u8(0x0200_0100).unwrap(), 0x00);
    assert_eq!(machine.memory_map.read_u8(0x0300_0100).unwrap(), 0x00);
    assert_eq!(machine.memory_map.read_u8(0x0300_7E00).unwrap(), 0x5A);
    assert_eq!(machine.memory_map.read_u8(0x0500_0000).unwrap(), 0x00);
    assert_eq!(machine.memory_map.read_u8(0x0600_0000).unwrap(), 0x00);
    assert_eq!(machine.memory_map.read_u8(0x0700_0000).unwrap(), 0x00);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_RCNT_OFFSET))?, 0x8000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET))?, 0x0200);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET))?, 0x0080);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET))?, 0x0000);
            Ok(())
        })
        .unwrap();

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R1_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);
}

#[test]
fn thumb_register_ram_reset_uses_hle_without_a_loaded_bios_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0100;
    write_halfword(&mut machine, instruction_address, THUMB_REGISTER_RAM_RESET_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET), 0x1234))
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0x20)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_REGISTER_RAM_RESET_OPCODE));
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags: 0x20 })
    ));
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_RCNT_OFFSET))?, 0x8000);
            Ok(())
        })
        .unwrap();

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R1_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}

#[test]
fn thumb_register_ram_reset_instruction_step_includes_serial_reset_store_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0100;
    write_halfword(&mut machine, instruction_address, THUMB_REGISTER_RAM_RESET_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0x20)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 67);
}

#[test]
fn arm_skip_bios_register_ram_reset_records_work_ram_clears_in_execution_diagnostics() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_REGISTER_RAM_RESET_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0x9796_9594u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.memory_map.write_u8(0x0203_FFFF, 0xA5).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x01)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags: 0x01 })
    ));
    assert_eq!(machine.memory_map.read_u8(0x0203_FFFF).unwrap(), 0x00);

    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();
    assert!(execution_error.message().contains("recent work RAM writes:"));
    assert!(
        execution_error
            .message()
            .contains("Arm 0x08000000 HLE RegisterRamReset: store8 0x0203FFFF <- 0x00000000")
    );
}

#[test]
fn arm_skip_bios_register_ram_reset_resets_machine_owned_display_runtime_state() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_REGISTER_RAM_RESET_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine.memory_map.write_video_ram_halfword(0, 0x001F).unwrap();
    machine
        .memory_map
        .write_video_ram_halfword(159u32 * 240 * 2, 0x03E0)
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            machine
                .ppu_controller
                .write_display_control(register_bank, 0x0403)?;
            machine.ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pa,
                0x0100,
            )?;
            machine.ppu_controller.write_affine_background_parameter(
                register_bank,
                GbaAffineBackgroundId::Background2,
                GbaAffineBackgroundParameterComponent::Pd,
                0x0100,
            )?;
            machine
                .ppu_controller
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundReferenceAxis::X,
                    GbaAffineBackgroundReferenceHalfword::Low,
                    0,
                )?;
            machine
                .ppu_controller
                .write_affine_background_reference_halfword(
                    register_bank,
                    GbaAffineBackgroundId::Background2,
                    GbaAffineBackgroundReferenceAxis::Y,
                    GbaAffineBackgroundReferenceHalfword::Low,
                    0,
                )?;
            Ok(())
        })
        .unwrap();

    let pre_reset_frame_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    assert_eq!(pre_reset_frame_outcome.ppu_step_outcome().vblank_entry_count(), 1);
    assert_eq!(machine.visible_frame().captured_scanline_count(), 160);
    assert_eq!(machine.visible_frame().color(0, 0), Some(GbaPpuColor::new(0x001F)));
    assert!(machine.completed_frame().is_some());

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x80)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags: 0x80 })
    ));
    assert_eq!(machine.visible_frame().captured_scanline_count(), 0);
    assert_eq!(machine.visible_frame().color(0, 0), None);
    assert!(machine.completed_frame().is_none());
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.vertical_count(), 0);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET))?, 0x0080);
            Ok(())
        })
        .unwrap();

    machine.arm7tdmi_execution_enabled = false;

    let post_reset_hblank_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

    assert_eq!(
        post_reset_hblank_outcome
            .ppu_step_outcome()
            .hblank_start_count(),
        1
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.vertical_count(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn arm_register_ram_reset_preserves_loaded_media_and_live_cartridge_hardware_state() {
    const GBA_FLASH_SAVE_START_ADDRESS: u32 = 0x0E00_0000;
    const GBA_GPIO_DATA_ADDRESS: u32 = 0x0800_00C4;
    const GBA_GPIO_DIRECTION_ADDRESS: u32 = 0x0800_00C6;
    const GBA_GPIO_CONTROL_ADDRESS: u32 = 0x0800_00C8;

    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_REGISTER_RAM_RESET_OPCODE.to_le_bytes());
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
    machine.memory_map.write_u8(0x0200_0100, 0xCC).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET), 0x1234)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), 0xFFFF)?;
            Ok(())
        })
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
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0xFF)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let post_reset_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_REGISTER_RAM_RESET_OPCODE);
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags: 0xFF })
    ));
    assert_eq!(machine.memory_map.read_u8(0x0200_0100).unwrap(), 0);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET))?, 0x0080);
            Ok(())
        })
        .unwrap();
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
fn arm_register_ram_reset_instruction_step_includes_selected_memory_clear_and_register_reset_cycles() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_REGISTER_RAM_RESET_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0xFF)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 451380);
}
