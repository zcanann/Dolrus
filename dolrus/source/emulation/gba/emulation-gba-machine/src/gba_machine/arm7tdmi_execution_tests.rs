use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::GbaMachine;
use crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionExecutionOutcome;

#[test]
fn executes_next_arm_instruction_and_advances_the_biased_program_counter() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_word(&mut machine, instruction_address, 0xE3A0_0001);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(instruction_step.cycle_count(), 6);
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(_)
    ));
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 12
    );
}

#[test]
fn executes_next_thumb_instruction_and_advances_the_biased_program_counter() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0100;
    write_halfword(&mut machine, instruction_address, 0x21AB);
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
    assert_eq!(instruction_step.opcode_bits(), 0x0000_21AB);
    assert_eq!(instruction_step.cycle_count(), 3);
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(_)
    ));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xAB);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
}

#[test]
fn executes_arm_loads_through_the_machine_memory_map() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0200;
    let data_address = 0x0200_0300;
    write_word(&mut machine, instruction_address, 0xE590_1000);
    write_word(&mut machine, data_address, 0x1357_9BDF);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.cycle_count(), 13);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1357_9BDF);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 12
    );
}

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

fn write_halfword(
    machine: &mut GbaMachine,
    address: u32,
    value: u16,
) {
    let [lower_byte, upper_byte] = value.to_le_bytes();
    machine.memory_map.write_u8(address, lower_byte).unwrap();
    machine.memory_map.write_u8(address + 1, upper_byte).unwrap();
}

fn write_word(
    machine: &mut GbaMachine,
    address: u32,
    value: u32,
) {
    let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
    machine.memory_map.write_u8(address, byte_0).unwrap();
    machine.memory_map.write_u8(address + 1, byte_1).unwrap();
    machine.memory_map.write_u8(address + 2, byte_2).unwrap();
    machine.memory_map.write_u8(address + 3, byte_3).unwrap();
}
