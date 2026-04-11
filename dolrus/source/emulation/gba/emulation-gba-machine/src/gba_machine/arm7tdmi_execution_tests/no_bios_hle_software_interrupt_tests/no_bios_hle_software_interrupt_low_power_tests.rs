use super::no_bios_hle_software_interrupt_test_support::*;

#[test]
fn arm_halt_enters_halt_low_power_state_without_touching_general_registers() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_00A0;
    write_word(&mut machine, instruction_address, ARM_HALT_OPCODE);
    write_word(&mut machine, instruction_address + 4, ARM_FALLTHROUGH_MOV_R1_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x1111_1111)?;
            register_file.write_register(1, 0x2222_2222)?;
            register_file.write_register(2, 0x3333_3333)?;
            register_file.write_register(3, 0x4444_4444)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), ARM_HALT_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Halt)
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1111_1111);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x2222_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x3333_3333);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x4444_4444);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 12
    );
}

#[test]
fn arm_stop_enters_stop_low_power_state_without_touching_general_registers() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_00B0;
    write_word(&mut machine, instruction_address, ARM_STOP_OPCODE);
    write_word(&mut machine, instruction_address + 4, ARM_FALLTHROUGH_MOV_R1_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x5555_5555)?;
            register_file.write_register(1, 0x6666_6666)?;
            register_file.write_register(2, 0x7777_7777)?;
            register_file.write_register(3, 0x8888_8888)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), ARM_STOP_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Stop)
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x5555_5555);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x6666_6666);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x7777_7777);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x8888_8888);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 12
    );
}

#[test]
fn arm_custom_halt_uses_r2_low_byte_and_enters_halt_without_touching_general_registers() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_00E0;
    write_word(&mut machine, instruction_address, ARM_CUSTOM_HALT_OPCODE);
    write_word(&mut machine, instruction_address + 4, ARM_FALLTHROUGH_MOV_R1_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x1111_1111)?;
            register_file.write_register(1, 0x2222_2222)?;
            register_file.write_register(2, 0x1234_5600)?;
            register_file.write_register(3, 0x4444_4444)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), ARM_CUSTOM_HALT_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::CustomHalt { halt_control: 0x00 })
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1111_1111);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x2222_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x1234_5600);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x4444_4444);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 12
    );
}

#[test]
fn arm_halt_clears_stale_visible_haltcnt_bits() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0120;
    write_word(&mut machine, instruction_address, ARM_HALT_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 0x5501))
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Halt)
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?, 0x0001);
            Ok(())
        })
        .unwrap();
}

#[test]
fn thumb_halt_enters_halt_low_power_state_without_touching_general_registers() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_00D0;
    write_halfword(&mut machine, instruction_address, THUMB_HALT_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0x1357_9BDF)?;
            register_file.write_register(1, 0x2468_ACE0)?;
            register_file.write_register(2, 0x0BAD_F00D)?;
            register_file.write_register(3, 0xDEAD_BEEF)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_HALT_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Halt)
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1357_9BDF);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x2468_ACE0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x0BAD_F00D);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0xDEAD_BEEF);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
}

#[test]
fn thumb_custom_halt_preserves_visible_low_haltcnt_bits_while_entering_stop() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0130;
    write_halfword(&mut machine, instruction_address, THUMB_CUSTOM_HALT_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 0x0001))
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(2, 0x0000_00D5)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::CustomHalt { halt_control: 0xD5 })
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?, 0x5501);
            Ok(())
        })
        .unwrap();
}

#[test]
fn thumb_stop_enters_stop_low_power_state_without_touching_general_registers() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_00C0;
    write_halfword(&mut machine, instruction_address, THUMB_STOP_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0xAAAA_AAAA)?;
            register_file.write_register(1, 0xBBBB_BBBB)?;
            register_file.write_register(2, 0xCCCC_CCCC)?;
            register_file.write_register(3, 0xDDDD_DDDD)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_STOP_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Stop)
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0xAAAA_AAAA);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xBBBB_BBBB);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0xCCCC_CCCC);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0xDDDD_DDDD);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
}

#[test]
fn thumb_custom_halt_uses_r2_low_byte_and_enters_stop_without_touching_general_registers() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_00F0;
    write_halfword(&mut machine, instruction_address, THUMB_CUSTOM_HALT_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0xAAAA_AAAA)?;
            register_file.write_register(1, 0xBBBB_BBBB)?;
            register_file.write_register(2, 0x1234_5680)?;
            register_file.write_register(3, 0xDDDD_DDDD)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_CUSTOM_HALT_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::CustomHalt { halt_control: 0x80 })
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0xAAAA_AAAA);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xBBBB_BBBB);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x1234_5680);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0xDDDD_DDDD);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
}

#[test]
fn thumb_halt_instruction_step_includes_haltcnt_store_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_00D0;
    write_halfword(&mut machine, instruction_address, THUMB_HALT_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 61);
}

#[test]
fn arm_halt_instruction_step_includes_haltcnt_store_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_00A0;
    write_word(&mut machine, instruction_address, ARM_HALT_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 70);
}

#[test]
fn thumb_stop_instruction_step_includes_haltcnt_store_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_00C0;
    write_halfword(&mut machine, instruction_address, THUMB_STOP_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 61);
}

#[test]
fn arm_stop_instruction_step_includes_haltcnt_store_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_00B0;
    write_word(&mut machine, instruction_address, ARM_STOP_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 70);
}

#[test]
fn arm_custom_halt_instruction_step_includes_haltcnt_store_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0100;
    write_word(&mut machine, instruction_address, ARM_CUSTOM_HALT_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, 0x0000_0000)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 70);
}

#[test]
fn thumb_custom_halt_instruction_step_includes_haltcnt_store_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0110;
    write_halfword(&mut machine, instruction_address, THUMB_CUSTOM_HALT_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(2, 0x0000_0080)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.cycle_count(), 61);
}
