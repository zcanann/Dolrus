use super::no_bios_hle_software_interrupt_test_support::*;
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
