use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::prefetch_assertion_support::{expected_post_refill_program_counter, read_program_status_register};
use super::super::prefetch_scenarios::ExceptionPrefetchExpectation;
use super::shared_exception_assertion_support::{
    ARM_EXCEPTION_PREFETCH_PROFILE, EXCEPTION_BASELINE_WAITCNT, EXCEPTION_PREFETCHED_WAITCNT, ExceptionPrefetchProfile, THUMB_EXCEPTION_PREFETCH_PROFILE,
    assert_exception_post_state, assert_exception_prefetch_cycle_counts, assert_exception_source_step, assert_exception_step,
    assert_exception_vector_target_step,
};

pub(in super::super::super) fn assert_arm_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    assert_exception_prefetch_behavior_for_profile(build_machine, expectation, ARM_EXCEPTION_PREFETCH_PROFILE);
}

pub(in super::super::super) fn assert_thumb_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    assert_exception_prefetch_behavior_for_profile(build_machine, expectation, THUMB_EXCEPTION_PREFETCH_PROFILE);
}

fn assert_exception_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
    profile: ExceptionPrefetchProfile,
) {
    assert_exception_prefetch_cycle_counts(build_machine, profile);

    let mut baseline_machine = build_machine(EXCEPTION_BASELINE_WAITCNT);
    assert_exception_machine_behavior(&mut baseline_machine, profile.baseline_cycle_counts, expectation, profile);

    let mut prefetched_machine = build_machine(EXCEPTION_PREFETCHED_WAITCNT);
    assert_exception_machine_behavior(&mut prefetched_machine, profile.prefetched_cycle_counts, expectation, profile);
}

fn assert_exception_machine_behavior(
    machine: &mut GbaMachine,
    expected_cycle_counts: [u32; 3],
    expectation: ExceptionPrefetchExpectation,
    profile: ExceptionPrefetchProfile,
) {
    let expected_saved_program_status_register = read_program_status_register(machine);
    let expected_post_exception_program_counter = expected_post_refill_program_counter(ArmExecutionMode::Arm, expectation.vector_instruction_address);
    let expected_link_register_value = profile
        .exception_instruction_address
        .wrapping_add(profile.instruction_execution_mode.instruction_width_bytes());

    super::super::prefetch_assertion_support::assert_program_status_register_execution_mode(
        expected_saved_program_status_register,
        profile.instruction_execution_mode,
    );

    assert_exception_source_step(
        machine,
        profile.instruction_execution_mode,
        profile.source_instruction_address,
        profile.source_opcode_bits,
        expected_cycle_counts[0],
    );
    assert_exception_step(
        machine,
        profile.instruction_execution_mode,
        profile.exception_instruction_address,
        expectation.exception_opcode_bits,
        expected_cycle_counts[1],
    );
    assert_exception_post_state(
        machine,
        expected_saved_program_status_register,
        expectation.expected_privilege_mode,
        expected_link_register_value,
        expected_post_exception_program_counter,
    );
    assert_exception_vector_target_step(machine, expectation);
}
