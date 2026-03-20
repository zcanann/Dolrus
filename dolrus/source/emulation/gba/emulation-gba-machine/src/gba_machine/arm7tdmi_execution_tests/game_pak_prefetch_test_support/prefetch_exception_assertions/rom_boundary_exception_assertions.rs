use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::prefetch_assertion_support::{assert_prefetch_cycle_counts, expected_post_refill_program_counter, read_program_status_register};
use super::super::prefetch_scenarios::ExceptionPrefetchExpectation;
use super::shared_exception_assertion_support::{
    ARM_ROM0_TO_ROM1_EXCEPTION_PREFETCH_PROFILE, ARM_ROM1_TO_ROM2_EXCEPTION_PREFETCH_PROFILE, EXCEPTION_BASELINE_WAITCNT, EXCEPTION_PREFETCHED_WAITCNT,
    RomBoundaryExceptionPrefetchProfile, THUMB_ROM0_TO_ROM1_EXCEPTION_PREFETCH_PROFILE, THUMB_ROM1_TO_ROM2_EXCEPTION_PREFETCH_PROFILE,
    assert_exception_post_state, assert_exception_step, assert_exception_vector_target_step,
};

pub(in super::super::super) fn assert_arm_rom0_to_rom1_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    assert_rom_boundary_exception_prefetch_behavior_for_profile(build_machine, expectation, ARM_ROM0_TO_ROM1_EXCEPTION_PREFETCH_PROFILE);
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    assert_rom_boundary_exception_prefetch_behavior_for_profile(build_machine, expectation, ARM_ROM1_TO_ROM2_EXCEPTION_PREFETCH_PROFILE);
}

pub(in super::super::super) fn assert_thumb_rom0_to_rom1_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    assert_rom_boundary_exception_prefetch_behavior_for_profile(build_machine, expectation, THUMB_ROM0_TO_ROM1_EXCEPTION_PREFETCH_PROFILE);
}

pub(in super::super::super) fn assert_thumb_rom1_to_rom2_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
) {
    assert_rom_boundary_exception_prefetch_behavior_for_profile(build_machine, expectation, THUMB_ROM1_TO_ROM2_EXCEPTION_PREFETCH_PROFILE);
}

fn assert_rom_boundary_exception_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    expectation: ExceptionPrefetchExpectation,
    profile: RomBoundaryExceptionPrefetchProfile,
) {
    assert_prefetch_cycle_counts(
        build_machine,
        EXCEPTION_BASELINE_WAITCNT,
        EXCEPTION_PREFETCHED_WAITCNT,
        profile.baseline_cycle_counts,
        profile.prefetched_cycle_counts,
    );

    let mut baseline_machine = build_machine(EXCEPTION_BASELINE_WAITCNT);
    assert_rom_boundary_exception_machine_behavior(&mut baseline_machine, profile, profile.baseline_cycle_counts[0], expectation);

    let mut prefetched_machine = build_machine(EXCEPTION_PREFETCHED_WAITCNT);
    assert_rom_boundary_exception_machine_behavior(&mut prefetched_machine, profile, profile.prefetched_cycle_counts[0], expectation);
}

fn assert_rom_boundary_exception_machine_behavior(
    machine: &mut GbaMachine,
    profile: RomBoundaryExceptionPrefetchProfile,
    exception_cycle_count: u32,
    expectation: ExceptionPrefetchExpectation,
) {
    let expected_saved_program_status_register = read_program_status_register(machine);
    let expected_post_exception_program_counter = expected_post_refill_program_counter(ArmExecutionMode::Arm, expectation.vector_instruction_address);
    let expected_link_register_value = profile
        .instruction_address
        .wrapping_add(profile.instruction_execution_mode.instruction_width_bytes());

    super::super::prefetch_assertion_support::assert_program_status_register_execution_mode(
        expected_saved_program_status_register,
        profile.instruction_execution_mode,
    );
    assert_exception_step(
        machine,
        profile.instruction_execution_mode,
        profile.instruction_address,
        expectation.exception_opcode_bits,
        exception_cycle_count,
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
