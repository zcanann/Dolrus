use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::GbaMachine;
use super::prefetch_assertion_support::{assert_prefetch_cycle_counts, assert_register_expectation};
use super::prefetch_scenarios::{ExceptionPrefetchExpectation, RegisterExpectation};

const EXCEPTION_BASELINE_WAITCNT: u16 = 0x0404;
const EXCEPTION_PREFETCHED_WAITCNT: u16 = 0x4404;

const ARM_EXCEPTION_BASELINE_CYCLE_COUNTS: [u32; 3] = [14, 8, 1];
const ARM_EXCEPTION_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [13, 3, 1];
const THUMB_EXCEPTION_BASELINE_CYCLE_COUNTS: [u32; 3] = [11, 5, 1];
const THUMB_EXCEPTION_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [10, 3, 1];

const ARM_EXCEPTION_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
const THUMB_EXCEPTION_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;
const VECTOR_TARGET_CYCLE_COUNT: u32 = 1;
const SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};

pub(in super::super) fn assert_arm_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    assert_arm_exception_prefetch_cycle_counts(build_machine);

    let mut baseline_machine = build_machine(EXCEPTION_BASELINE_WAITCNT);
    assert_arm_exception_machine_behavior(&mut baseline_machine, ARM_EXCEPTION_BASELINE_CYCLE_COUNTS, expectation);

    let mut prefetched_machine = build_machine(EXCEPTION_PREFETCHED_WAITCNT);
    assert_arm_exception_machine_behavior(&mut prefetched_machine, ARM_EXCEPTION_PREFETCHED_CYCLE_COUNTS, expectation);
}

pub(in super::super) fn assert_thumb_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    assert_thumb_exception_prefetch_cycle_counts(build_machine);

    let mut baseline_machine = build_machine(EXCEPTION_BASELINE_WAITCNT);
    assert_thumb_exception_machine_behavior(&mut baseline_machine, THUMB_EXCEPTION_BASELINE_CYCLE_COUNTS, expectation);

    let mut prefetched_machine = build_machine(EXCEPTION_PREFETCHED_WAITCNT);
    assert_thumb_exception_machine_behavior(&mut prefetched_machine, THUMB_EXCEPTION_PREFETCHED_CYCLE_COUNTS, expectation);
}

fn assert_arm_exception_machine_behavior(
    machine: &mut GbaMachine,
    expected_cycle_counts: [u32; 3],
    expectation: ExceptionPrefetchExpectation,
) {
    let expected_saved_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let expected_post_exception_program_counter = expected_post_exception_program_counter(expectation.vector_instruction_address);

    assert_eq!(expected_saved_program_status_register.execution_mode(), ArmExecutionMode::Arm);

    assert_exception_source_step(
        machine,
        ArmExecutionMode::Arm,
        0x0800_0000,
        ARM_EXCEPTION_SOURCE_OPCODE_BITS,
        expected_cycle_counts[0],
    );
    assert_exception_step(
        machine,
        ArmExecutionMode::Arm,
        0x0800_0004,
        expectation.exception_opcode_bits,
        expected_cycle_counts[1],
    );
    assert_exception_post_state(
        machine,
        expected_saved_program_status_register,
        expectation.expected_privilege_mode,
        0x0800_0008,
        expected_post_exception_program_counter,
    );
    assert_exception_vector_target_step(machine, expectation);
}

fn assert_thumb_exception_machine_behavior(
    machine: &mut GbaMachine,
    expected_cycle_counts: [u32; 3],
    expectation: ExceptionPrefetchExpectation,
) {
    let expected_saved_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let expected_post_exception_program_counter = expected_post_exception_program_counter(expectation.vector_instruction_address);

    assert_eq!(expected_saved_program_status_register.execution_mode(), ArmExecutionMode::Thumb);

    assert_exception_source_step(
        machine,
        ArmExecutionMode::Thumb,
        0x0800_0000,
        THUMB_EXCEPTION_SOURCE_OPCODE_BITS,
        expected_cycle_counts[0],
    );
    assert_exception_step(
        machine,
        ArmExecutionMode::Thumb,
        0x0800_0002,
        expectation.exception_opcode_bits,
        expected_cycle_counts[1],
    );
    assert_exception_post_state(
        machine,
        expected_saved_program_status_register,
        expectation.expected_privilege_mode,
        0x0800_0004,
        expected_post_exception_program_counter,
    );
    assert_exception_vector_target_step(machine, expectation);
}

fn assert_arm_exception_prefetch_cycle_counts(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        EXCEPTION_BASELINE_WAITCNT,
        EXCEPTION_PREFETCHED_WAITCNT,
        ARM_EXCEPTION_BASELINE_CYCLE_COUNTS,
        ARM_EXCEPTION_PREFETCHED_CYCLE_COUNTS,
    );
}

fn assert_thumb_exception_prefetch_cycle_counts(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        EXCEPTION_BASELINE_WAITCNT,
        EXCEPTION_PREFETCHED_WAITCNT,
        THUMB_EXCEPTION_BASELINE_CYCLE_COUNTS,
        THUMB_EXCEPTION_PREFETCHED_CYCLE_COUNTS,
    );
}

fn assert_exception_source_step(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    cycle_count: u32,
) {
    assert_next_instruction_step(machine, execution_mode, instruction_address, opcode_bits, cycle_count);
    assert_register_expectation(machine, SOURCE_REGISTER_EXPECTATION);
}

fn assert_exception_step(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    cycle_count: u32,
) {
    assert_next_instruction_step(machine, execution_mode, instruction_address, opcode_bits, cycle_count);
}

fn assert_exception_post_state(
    machine: &GbaMachine,
    expected_saved_program_status_register: ArmProgramStatusRegister,
    expected_privilege_mode: ArmPrivilegeMode,
    expected_link_register_value: u32,
    expected_post_exception_program_counter: u32,
) {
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
        expected_link_register_value
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_exception_program_counter
    );
}

fn assert_exception_vector_target_step(
    machine: &mut GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        expectation.vector_instruction_address,
        expectation.vector_opcode_bits,
        VECTOR_TARGET_CYCLE_COUNT,
    );
    assert_register_expectation(machine, expectation.target_register_expectation);
}

fn expected_post_exception_program_counter(vector_instruction_address: u32) -> u32 {
    vector_instruction_address.wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes().wrapping_mul(2))
}

fn assert_next_instruction_step(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    cycle_count: u32,
) {
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), execution_mode);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), opcode_bits);
    assert_eq!(instruction_step.cycle_count(), cycle_count);
}
