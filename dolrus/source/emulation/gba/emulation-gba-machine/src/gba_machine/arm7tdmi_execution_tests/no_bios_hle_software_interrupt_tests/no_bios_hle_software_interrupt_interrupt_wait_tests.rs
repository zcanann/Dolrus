use super::no_bios_hle_software_interrupt_test_support::*;

#[test]
fn thumb_intr_wait_returns_immediately_when_the_requested_interrupt_was_already_acknowledged() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0020;
    write_halfword(&mut machine, instruction_address, THUMB_INTR_WAIT_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    write_halfword(&mut machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, GbaInterruptKind::VBlank.bit_mask());
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0))
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(1, u32::from(GbaInterruptKind::VBlank.bit_mask()))?;
            register_file.write_register(2, 0x2222_2222)?;
            register_file.write_register(3, 0x3333_3333)?;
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
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, None);
    assert_eq!(
        machine
            .memory_map
            .load(GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap() as u16,
        0
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        u32::from(GbaInterruptKind::VBlank.bit_mask())
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x2222_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x3333_3333);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
    assert_eq!(instruction_step.cycle_count(), 62);
}

#[test]
fn thumb_intr_wait_preserves_unrequested_acknowledged_flags_when_consuming_the_requested_mask() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0030;
    let interrupt_mask = GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::Timer0.bit_mask();
    let acknowledged_flags = GbaInterruptKind::VBlank.bit_mask() | GbaInterruptKind::Keypad.bit_mask();
    write_halfword(&mut machine, instruction_address, THUMB_INTR_WAIT_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    write_halfword(&mut machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, acknowledged_flags);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0))
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(1, u32::from(interrupt_mask))?;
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
            interrupt_mask,
        })
    );
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, None);
    assert_eq!(
        read_halfword(&mut machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS),
        GbaInterruptKind::Keypad.bit_mask()
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            Ok(())
        })
        .unwrap();
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
    assert_eq!(instruction_step.cycle_count(), 62);
}

#[test]
fn thumb_vblank_intr_wait_discards_old_acknowledged_vblank_flags_and_enters_halt() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0040;
    write_halfword(&mut machine, instruction_address, THUMB_VBLANK_INTR_WAIT_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_halfword(&mut machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, GbaInterruptKind::VBlank.bit_mask());
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0))
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0xAAAA_AAAA)?;
            register_file.write_register(1, 0xBBBB_BBBB)?;
            register_file.write_register(2, 0x2222_2222)?;
            register_file.write_register(3, 0x3333_3333)?;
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
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, Some(GbaInterruptKind::VBlank.bit_mask()));
    assert_eq!(
        machine
            .memory_map
            .load(GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap() as u16,
        0
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        u32::from(GbaInterruptKind::VBlank.bit_mask())
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x2222_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x3333_3333);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS + 8
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Supervisor
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Arm
    );
    assert_eq!(instruction_step.cycle_count(), 62);
}

#[test]
fn thumb_intr_wait_without_acknowledged_flags_enters_halt_with_only_the_read_and_ime_access_costs() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0050;
    write_halfword(&mut machine, instruction_address, THUMB_INTR_WAIT_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    write_halfword(&mut machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, 0);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0))
        .unwrap();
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

    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::IntrWait {
            discard_existing: false,
            interrupt_mask: GbaInterruptKind::VBlank.bit_mask(),
        })
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, Some(GbaInterruptKind::VBlank.bit_mask()));
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS + 8
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Supervisor
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Arm
    );
    assert_eq!(instruction_step.cycle_count(), 61);
}
