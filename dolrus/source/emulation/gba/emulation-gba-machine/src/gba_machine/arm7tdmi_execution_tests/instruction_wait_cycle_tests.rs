use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::GbaMachine;
use super::execution_test_support::{write_halfword, write_word};

#[test]
fn arm_multiply_cycle_count_scales_with_the_multiplier_value_width() {
    let mut fast_machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0500;
    write_word(&mut fast_machine, instruction_address, 0xE001_0392);
    fast_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, 7)?;
            register_file.write_register(3, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let fast_step = fast_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fast_step.cycle_count(), 7);
    assert_eq!(fast_machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);

    let mut slow_machine = GbaMachine::new().unwrap();
    write_word(&mut slow_machine, instruction_address, 0xE001_0392);
    slow_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, 7)?;
            register_file.write_register(3, 0x1234_5678)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let slow_step = slow_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(slow_step.cycle_count(), 10);
    assert_eq!(slow_machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x7F6E_5D48);
}

#[test]
fn thumb_multiply_cycle_count_scales_with_the_destination_operand_width() {
    let instruction_address = 0x0200_0600;

    let mut fast_machine = GbaMachine::new().unwrap();
    write_halfword(&mut fast_machine, instruction_address, 0x4351);
    fast_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 7)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let fast_step = fast_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fast_step.cycle_count(), 4);
    assert_eq!(fast_machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);

    let mut slow_machine = GbaMachine::new().unwrap();
    write_halfword(&mut slow_machine, instruction_address, 0x4351);
    slow_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0x1234_5678)?;
            register_file.write_register(2, 2)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let slow_step = slow_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(slow_step.cycle_count(), 7);
    assert_eq!(slow_machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x2468_ACF0);
}

#[test]
fn arm_register_shift_cycle_count_includes_the_internal_shift_wait() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0700;
    write_word(&mut machine, instruction_address, 0xE1A0_1210);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 3)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0xE1A0_1210);
    assert_eq!(instruction_step.cycle_count(), 7);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 6);
}

#[test]
fn arm_register_shift_wait_cycles_do_not_apply_when_the_condition_fails() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0710;
    write_word(&mut machine, instruction_address, 0x11A0_1210);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 3)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0x11A0_1210);
    assert_eq!(instruction_step.cycle_count(), 6);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0);
}

#[test]
fn thumb_register_shift_cycle_count_includes_the_internal_shift_wait() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0720;
    write_halfword(&mut machine, instruction_address, 0x4091);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 3)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0x0000_4091);
    assert_eq!(instruction_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 6);
}
