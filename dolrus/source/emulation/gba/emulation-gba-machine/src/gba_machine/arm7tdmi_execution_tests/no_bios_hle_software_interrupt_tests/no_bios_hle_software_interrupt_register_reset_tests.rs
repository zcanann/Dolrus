use super::no_bios_hle_software_interrupt_test_support::*;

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
