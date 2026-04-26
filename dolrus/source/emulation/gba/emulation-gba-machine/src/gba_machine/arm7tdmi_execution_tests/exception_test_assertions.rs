use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};

use super::super::GbaMachine;

fn assert_prefetch_state_cleared(machine: &GbaMachine) {
    assert_eq!(machine.arm7tdmi_game_pak_prefetch_state, None);
}

pub(super) fn assert_arm_condition_failed_exception_fallthrough(
    mut machine: GbaMachine,
    opcode_bits: u32,
    instruction_cycle_count: u32,
) {
    let expected_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), opcode_bits);
    assert_eq!(instruction_step.cycle_count(), instruction_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert!(
        !machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap()
            .has_saved_program_status_register()
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let first_fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(first_fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(first_fallthrough_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(first_fallthrough_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert!(
        !machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap()
            .has_saved_program_status_register()
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0
    );

    let second_fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(second_fallthrough_step.instruction_address(), 0x0800_0008);
    assert_eq!(second_fallthrough_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(second_fallthrough_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert!(
        !machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap()
            .has_saved_program_status_register()
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0
    );
}

pub(super) fn assert_arm_exception_entry_refill(
    mut machine: GbaMachine,
    opcode_bits: u32,
    instruction_cycle_count: u32,
    vector_instruction_address: u32,
    vector_opcode_bits: u32,
    target_register_index: usize,
    target_register_value: u32,
    expected_privilege_mode: ArmPrivilegeMode,
) {
    let expected_saved_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let expected_post_exception_program_counter = vector_instruction_address.wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes().wrapping_mul(2));
    let exception_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(expected_saved_program_status_register.execution_mode(), ArmExecutionMode::Arm);

    assert_eq!(exception_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(exception_step.instruction_address(), 0x0800_0000);
    assert_eq!(exception_step.opcode_bits(), opcode_bits);
    assert_eq!(exception_step.cycle_count(), instruction_cycle_count);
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
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        expected_privilege_mode
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .irq_disabled()
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .negative()
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .carry()
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0004
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_exception_program_counter
    );
    assert_prefetch_state_cleared(&machine);

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), vector_instruction_address);
    assert_eq!(target_step.opcode_bits(), vector_opcode_bits);
    assert_eq!(target_step.cycle_count(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(target_register_index)
            .unwrap(),
        target_register_value
    );
}

pub(super) fn assert_thumb_exception_entry_refill(
    mut machine: GbaMachine,
    opcode_bits: u32,
    instruction_cycle_count: u32,
    vector_instruction_address: u32,
    vector_opcode_bits: u32,
    target_register_index: usize,
    target_register_value: u32,
    expected_privilege_mode: ArmPrivilegeMode,
) {
    let expected_saved_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let expected_post_exception_program_counter = vector_instruction_address.wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes().wrapping_mul(2));
    let exception_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(expected_saved_program_status_register.execution_mode(), ArmExecutionMode::Thumb);

    assert_eq!(exception_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(exception_step.instruction_address(), 0x0800_0000);
    assert_eq!(exception_step.opcode_bits(), opcode_bits);
    assert_eq!(exception_step.cycle_count(), instruction_cycle_count);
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
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        expected_privilege_mode
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .irq_disabled()
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .negative()
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .carry()
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0002
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_exception_program_counter
    );
    assert_prefetch_state_cleared(&machine);

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), vector_instruction_address);
    assert_eq!(target_step.opcode_bits(), vector_opcode_bits);
    assert_eq!(target_step.cycle_count(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(target_register_index)
            .unwrap(),
        target_register_value
    );
}
