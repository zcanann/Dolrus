use super::no_bios_hle_software_interrupt_test_support::*;

#[test]
fn arm_skip_bios_sound_driver_init_uses_hle_no_op_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_SOUND_DRIVER_INIT_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());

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
    assert_eq!(instruction_step.opcode_bits(), ARM_SOUND_DRIVER_INIT_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::SoundDriverInit)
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
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn thumb_skip_bios_sound_driver_main_uses_hle_no_op_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0100;
    write_halfword(&mut machine, instruction_address, THUMB_SOUND_DRIVER_MAIN_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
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
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_SOUND_DRIVER_MAIN_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::SoundDriverMain)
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
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R1_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}

#[test]
fn arm_skip_bios_sound_driver_get_jump_list_writes_callable_nop_entries_and_matches_mgba_register_clobbers() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_SOUND_DRIVER_GET_JUMP_LIST_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    let jump_list_address = 0x0200_2000;
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, jump_list_address)?;
            register_file.write_register(1, 0x1111_1111)?;
            register_file.write_register(2, 0x2222_2222)?;
            register_file.write_register(3, 0x3333_3333)?;
            register_file.write_register(4, 0x4444_4444)?;
            register_file.write_register(5, 0x5555_5555)?;
            register_file.write_register(6, 0x6666_6666)?;
            register_file.write_register(7, 0x7777_7777)?;
            register_file.write_register(8, 0x8888_8888)?;
            register_file.write_register(9, 0x9999_9999)?;
            register_file.write_register(10, 0xAAAA_AAAA)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_SOUND_DRIVER_GET_JUMP_LIST_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::SoundDriverGetJumpList {
            destination_address: jump_list_address,
        })
    );
    for entry_index in 0..36u32 {
        assert_eq!(
            read_word(&mut machine, jump_list_address + entry_index * 4),
            GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS
        );
    }
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), jump_list_address + 36 * 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x2222_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x4444_4444);
    assert_eq!(machine.arm7tdmi_register_file().read_register(10).unwrap(), 0xAAAA_AAAA);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn thumb_skip_bios_sound_driver_main_instruction_step_includes_fixed_bios_return_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_halfword(&mut machine, instruction_address, THUMB_SOUND_DRIVER_MAIN_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 57);
}

#[test]
fn arm_skip_bios_sound_driver_get_jump_list_instruction_step_includes_hle_bios_body_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0100;
    let jump_list_address = 0x0200_2000;
    write_word(&mut machine, instruction_address, ARM_SOUND_DRIVER_GET_JUMP_LIST_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, jump_list_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 291);
}
