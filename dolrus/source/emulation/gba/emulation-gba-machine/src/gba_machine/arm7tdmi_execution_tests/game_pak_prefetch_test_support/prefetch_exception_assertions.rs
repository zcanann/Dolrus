use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::prefetch_assertion_support::assert_register_expectation;
use super::prefetch_scenarios::{ExceptionPrefetchExpectation, RegisterExpectation};

pub(in super::super) fn assert_arm_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    let mut baseline_machine = build_machine(0x0404);
    assert_arm_exception_machine_behavior(&mut baseline_machine, 14, 8, expectation);

    let mut prefetched_machine = build_machine(0x4404);
    assert_arm_exception_machine_behavior(&mut prefetched_machine, 13, 3, expectation);
}

pub(in super::super) fn assert_thumb_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    let mut baseline_machine = build_machine(0x0404);
    assert_thumb_exception_machine_behavior(&mut baseline_machine, 11, 5, expectation);

    let mut prefetched_machine = build_machine(0x4404);
    assert_thumb_exception_machine_behavior(&mut prefetched_machine, 10, 3, expectation);
}

fn assert_arm_exception_machine_behavior(
    machine: &mut GbaMachine,
    expected_source_cycle_count: u32,
    expected_exception_cycle_count: u32,
    expectation: ExceptionPrefetchExpectation,
) {
    let expected_saved_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let expected_post_exception_program_counter = expectation
        .vector_instruction_address
        .wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes().wrapping_mul(2));
    let source_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let exception_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(source_step.instruction_address(), 0x0800_0000);
    assert_eq!(source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(source_step.cycle_count(), expected_source_cycle_count);
    assert_register_expectation(
        machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    assert_eq!(exception_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(exception_step.instruction_address(), 0x0800_0004);
    assert_eq!(exception_step.opcode_bits(), expectation.exception_opcode_bits);
    assert_eq!(exception_step.cycle_count(), expected_exception_cycle_count);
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
        expectation.expected_privilege_mode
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
        0x0800_0008
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_exception_program_counter
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), expectation.vector_instruction_address);
    assert_eq!(target_step.opcode_bits(), expectation.vector_opcode_bits);
    assert_eq!(target_step.cycle_count(), 1);
    assert_register_expectation(machine, expectation.target_register_expectation);
}

fn assert_thumb_exception_machine_behavior(
    machine: &mut GbaMachine,
    expected_source_cycle_count: u32,
    expected_exception_cycle_count: u32,
    expectation: ExceptionPrefetchExpectation,
) {
    let expected_saved_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let expected_post_exception_program_counter = expectation
        .vector_instruction_address
        .wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes().wrapping_mul(2));
    let source_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let exception_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(expected_saved_program_status_register.execution_mode(), ArmExecutionMode::Thumb);

    assert_eq!(source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(source_step.instruction_address(), 0x0800_0000);
    assert_eq!(source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(source_step.cycle_count(), expected_source_cycle_count);
    assert_register_expectation(
        machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    assert_eq!(exception_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(exception_step.instruction_address(), 0x0800_0002);
    assert_eq!(exception_step.opcode_bits(), expectation.exception_opcode_bits);
    assert_eq!(exception_step.cycle_count(), expected_exception_cycle_count);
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
        expectation.expected_privilege_mode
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

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), expectation.vector_instruction_address);
    assert_eq!(target_step.opcode_bits(), expectation.vector_opcode_bits);
    assert_eq!(target_step.cycle_count(), 1);
    assert_register_expectation(machine, expectation.target_register_expectation);
}
