use super::no_bios_hle_software_interrupt_test_support::*;

#[test]
fn thumb_intr_wait_returns_immediately_when_the_requested_interrupt_was_already_acknowledged() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0020;
    write_halfword(&mut machine, instruction_address, THUMB_INTR_WAIT_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    write_halfword(&mut machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, GbaInterruptKind::VBlank.bit_mask());
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(1, u32::from(GbaInterruptKind::VBlank.bit_mask()))?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_INTR_WAIT_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::IntrWait {
            discard_existing: false,
            interrupt_mask: GbaInterruptKind::VBlank.bit_mask(),
        })
    );
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(
        machine
            .memory_map
            .load(GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap() as u16,
        0
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
}

#[test]
fn thumb_vblank_intr_wait_discards_old_acknowledged_vblank_flags_and_enters_halt() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0040;
    write_halfword(&mut machine, instruction_address, THUMB_VBLANK_INTR_WAIT_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_halfword(&mut machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, GbaInterruptKind::VBlank.bit_mask());
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_VBLANK_INTR_WAIT_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::VBlankIntrWait)
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine
            .memory_map
            .load(GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap() as u16,
        0
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
}
