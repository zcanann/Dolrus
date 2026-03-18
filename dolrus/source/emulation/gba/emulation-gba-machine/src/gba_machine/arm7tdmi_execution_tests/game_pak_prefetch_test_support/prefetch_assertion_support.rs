use emulation_arm_core::ArmExecutionMode;

use super::super::super::GbaMachine;
use super::super::execution_test_support::execute_instruction_cycle_counts;
use super::prefetch_scenarios::RegisterExpectation;

pub(in super::super) fn assert_prefetch_cycle_counts<const STEP_COUNT: usize>(
    build_machine: fn(u16) -> GbaMachine,
    baseline_waitcnt: u16,
    prefetched_waitcnt: u16,
    expected_baseline_cycle_counts: [u32; STEP_COUNT],
    expected_prefetched_cycle_counts: [u32; STEP_COUNT],
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<STEP_COUNT>(build_machine(baseline_waitcnt));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<STEP_COUNT>(build_machine(prefetched_waitcnt));

    assert_eq!(baseline_cycle_counts, expected_baseline_cycle_counts);
    assert_eq!(prefetched_cycle_counts, expected_prefetched_cycle_counts);
}

pub(in super::super) fn assert_prefetched_first_instruction_cycle_count(
    build_machine: fn(u16) -> GbaMachine,
    baseline_waitcnt: u16,
    prefetched_waitcnt: u16,
    expected_baseline_cycle_count: u32,
    expected_prefetched_cycle_count: u32,
) {
    let baseline_cycle_count = build_machine(baseline_waitcnt)
        .execute_next_arm7tdmi_instruction()
        .unwrap()
        .cycle_count();
    let prefetched_cycle_count = build_machine(prefetched_waitcnt)
        .execute_next_arm7tdmi_instruction()
        .unwrap()
        .cycle_count();

    assert_eq!(baseline_cycle_count, expected_baseline_cycle_count);
    assert_eq!(prefetched_cycle_count, expected_prefetched_cycle_count);
}

pub(in super::super) fn assert_next_instruction_step(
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

pub(in super::super) fn expected_post_refill_program_counter(
    execution_mode: ArmExecutionMode,
    target_instruction_address: u32,
) -> u32 {
    target_instruction_address.wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2))
}

pub(in super::super) fn assert_register_expectation(
    machine: &GbaMachine,
    register_expectation: RegisterExpectation,
) {
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(register_expectation.register_index)
            .unwrap(),
        register_expectation.value
    );
}

pub(in super::super) fn assert_register_expectations(
    machine: &GbaMachine,
    register_expectations: &[RegisterExpectation],
) {
    for register_expectation in register_expectations {
        assert_register_expectation(machine, *register_expectation);
    }
}
