use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::GbaMachine;
use super::execution_test_support::{write_halfword, write_word};

#[test]
fn skips_the_sequential_program_counter_advance_after_control_transfer_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0400;
    write_word(&mut machine, instruction_address, 0xEA00_0001);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 0x14
    );
}

#[test]
fn thumb_control_transfer_refills_pipeline_with_the_target_execution_width() {
    let mut machine = GbaMachine::new().unwrap();
    let thumb_instruction_address = 0x0200_0100;
    let arm_instruction_address = 0x0200_0200;
    write_halfword(&mut machine, thumb_instruction_address, 0x4700);
    write_word(&mut machine, arm_instruction_address, 0xE3A0_1001);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, arm_instruction_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, thumb_instruction_address + 4)
        })
        .unwrap();

    let branch_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(branch_step.instruction_address(), thumb_instruction_address);
    assert_eq!(branch_step.opcode_bits(), 0x0000_4700);
    assert_eq!(branch_step.cycle_count(), 15);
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
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        arm_instruction_address + 8
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), arm_instruction_address);
    assert_eq!(target_step.opcode_bits(), 0xE3A0_1001);
    assert_eq!(target_step.cycle_count(), 6);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
}
